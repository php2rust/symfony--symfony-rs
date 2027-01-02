//! Port of Symfony\Component\Ldap\Adapter\ExtLdap\Query.php: a search,
//! paged with the paged results control when `pageSize` asks for it.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ldap Adapter/ExtLdap/Query.php

use std::sync::{Arc, Mutex, MutexGuard, PoisonError, Weak};

use php2rs_compatibility_tools::value::PhpArray;

use super::collection::Collection;
use super::connection::Connection;
use crate::adapter::abstract_query::{QueryOptions, resolve_options};
use crate::adapter::collection_interface::CollectionRef;
use crate::adapter::connection_interface::ConnectionInterface;
use crate::adapter::query_interface::{QueryInterface, SCOPE_BASE, SCOPE_ONE, SCOPE_SUB};
use crate::exception::{Class, Error};
use crate::php_ldap::{Control, Scope, Search, SearchResult};

/// `Query::class`.
pub const CLASS: &str = "Symfony\\Component\\Ldap\\Adapter\\ExtLdap\\Query";

/// `Query::PAGINATION_OID`.
pub const PAGINATION_OID: &str = crate::php_ldap::CONTROL_PAGEDRESULTS;

/// `class Query extends AbstractQuery`.
#[derive(Debug)]
pub struct Query {
    me: Weak<Self>,
    connection: Arc<Connection>,
    dn: String,
    filter: String,
    options: QueryOptions,
    results: Mutex<Option<Vec<SearchResult>>>,
}

impl Query {
    /// `new Query($connection, $dn, $query, $options)`.
    ///
    /// # Errors
    ///
    /// What the options resolver throws for the options.
    pub fn new(
        connection: Arc<Connection>,
        dn: &str,
        query: &str,
        options: &PhpArray,
    ) -> Result<Arc<Self>, Error> {
        let options = resolve_options(options)?;
        Ok(Arc::new_cyclic(|me| Self {
            me: me.clone(),
            connection,
            dn: dn.to_owned(),
            filter: query.to_owned(),
            options,
            results: Mutex::new(None),
        }))
    }

    /// `$this->options`.
    pub const fn options(&self) -> &QueryOptions {
        &self.options
    }

    fn results(&self) -> MutexGuard<'_, Option<Vec<SearchResult>>> {
        self.results.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// `getResource($idx)`.
    pub fn get_resource(&self, index: usize) -> Option<SearchResult> {
        self.results().as_ref()?.get(index).cloned()
    }

    /// `getResources()`: one result per page.
    pub fn get_resources(&self) -> Vec<SearchResult> {
        self.results().clone().unwrap_or_default()
    }

    /// Replaces what `getResources()` gives, as a PHP subclass can do with
    /// its own `getResources()`.
    pub fn set_resources(&self, resources: Vec<SearchResult>) {
        *self.results() = Some(resources);
    }

    /// `execute()` with the collection as its own class.
    ///
    /// # Errors
    ///
    /// `NotBoundException` before a bind, `LdapException` for a search
    /// that fails.
    pub fn execute_collection(&self) -> Result<Arc<Collection>, Error> {
        if self.results().is_none() {
            // If the connection is not bound, throw an exception. Users
            // should use an explicit bind call first.
            if !self.connection.is_bound() {
                return Err(Error::new(
                    Class::NotBound,
                    "Query execution is not possible without binding the connection first.",
                ));
            }
            let results = self.search()?;
            *self.results() = Some(results);
        }
        let me = self
            .me
            .upgrade()
            .ok_or_else(|| Error::new(Class::Ldap, "The query is gone."))?;
        Ok(Arc::new(Collection::new(Arc::clone(&self.connection), me)))
    }

    fn search(&self) -> Result<Vec<SearchResult>, Error> {
        let scope = match self.options.scope.as_str() {
            SCOPE_BASE => Scope::Base,
            SCOPE_ONE => Scope::One,
            SCOPE_SUB => Scope::Sub,
            other => {
                return Err(Error::new(
                    Class::Ldap,
                    format!("Could not search in scope \"{other}\"."),
                ));
            }
        };
        let max_items = self.options.max_items;
        let mut items_left = max_items;
        let mut page_size = self.options.page_size;
        // Deal with the logic to handle maxItems properly. If we can
        // satisfy it in one request based on pageSize, we don't need to
        // bother sending page control to the server so that it can
        // determine what we already know.
        if max_items != 0 && page_size > max_items {
            page_size = 0;
        } else if max_items != 0 {
            page_size = max_items.min(page_size);
        }
        let page_control = scope != Scope::Base && page_size > 0;
        let attributes: Vec<String> = self
            .options
            .filter
            .iter()
            .map(|a| a.to_string_lossy().into_owned())
            .collect();
        let mut results = Vec::new();
        let mut cookie: Vec<u8> = Vec::new();
        loop {
            let (controls, size_limit) = if page_control {
                // when the size limit is lower than the page size, servers
                // ignore the control and return the first entries again
                let size = if max_items == 0 {
                    page_size
                } else {
                    page_size.min(items_left)
                };
                (vec![Control::paged_results(size, true, &cookie)], 0)
            } else {
                (Vec::new(), items_left)
            };
            let search = Search {
                scope,
                base: &self.dn,
                filter: &self.filter,
                attributes: &attributes,
                attributes_only: self.options.attrs_only != 0,
                size_limit,
                time_limit: self.options.timeout,
                deref: self.options.deref,
                controls: &controls,
            };
            let outcome = self.connection.with_link(|link| {
                Ok(link
                    .search(&search)
                    .ok_or_else(|| (link.errno(), link.error())))
            })?;
            let result = match outcome {
                Ok(result) => result,
                Err((errno, error)) => {
                    let ldap_error = if errno == 0 {
                        String::new()
                    } else {
                        format!(" LDAP error was [{errno}] {error}")
                    };
                    return Err(Error::new(
                        Class::Ldap,
                        format!(
                            "Could not complete search with dn \"{}\", query \"{}\" and filters \"{}\".{ldap_error}.",
                            self.dn,
                            self.filter,
                            attributes.join(",")
                        ),
                    )
                    .with_code(i64::from(errno)));
                }
            };
            let next_cookie = result
                .controls
                .iter()
                .find_map(Control::paged_cookie)
                .unwrap_or_default();
            let count = i64::try_from(result.entries.len()).unwrap_or(i64::MAX);
            results.push(result);
            items_left -= items_left.min(count);
            if max_items != 0 && items_left == 0 {
                break;
            }
            if !page_control {
                break;
            }
            cookie = next_cookie;
            if cookie.is_empty() {
                break;
            }
        }
        Ok(results)
    }
}

impl QueryInterface for Query {
    fn execute(&self) -> Result<CollectionRef, Error> {
        Ok(self.execute_collection()? as CollectionRef)
    }
}
