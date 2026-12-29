//! `MongoDB\Client` and `MongoDB\Collection` (the `mongodb/mongodb`
//! package): the methods that the transport calls.
//!
//! Upstream: none

use std::sync::Arc;

use symfony_php_mongodb::{
    Bson, BulkWrite, ClientOptions, Collection, CollectionInterface as _, Document, Manager,
    MongoResult, ObjectId, Session, WriteConcern,
};

/// The documents of a `find()`, read in batches.
pub type Documents<'a> = Box<dyn Iterator<Item = MongoResult<Document>> + 'a>;

/// The `session` and `writeConcern` options of a write.
#[derive(Debug, Clone)]
pub struct WriteOptions {
    pub session: Option<Arc<Session>>,
    pub write_concern: WriteConcern,
}

/// `MongoDB\Client`, as the transport calls it.
pub trait ClientInterface {
    /// `getCollection($databaseName, $collectionName)`.
    fn get_collection(
        &self,
        database_name: &str,
        collection_name: &str,
    ) -> Arc<dyn CollectionInterface>;
}

/// `MongoDB\Collection`, as the transport calls it.
pub trait CollectionInterface: Send + Sync {
    /// `countDocuments($filter)`.
    ///
    /// # Errors
    ///
    /// The driver's exceptions.
    fn count_documents(&self, filter: Document) -> MongoResult<i64>;

    /// `createIndex($key, ['unique' => $unique])`: the name of the index.
    ///
    /// # Errors
    ///
    /// The driver's exceptions.
    fn create_index(&self, key: Document, unique: bool) -> MongoResult<String>;

    /// `deleteMany($filter)`: the number of deleted documents.
    ///
    /// # Errors
    ///
    /// The driver's exceptions.
    fn delete_many(&self, filter: Document) -> MongoResult<i64>;

    /// `deleteOne($filter, $options)`: the number of deleted documents.
    ///
    /// # Errors
    ///
    /// The driver's exceptions.
    fn delete_one(&self, filter: Document, options: &WriteOptions) -> MongoResult<i64>;

    /// `find($filter, ['limit' => $limit])`.
    ///
    /// # Errors
    ///
    /// The driver's exceptions.
    fn find(&self, filter: Document, limit: Option<i64>) -> MongoResult<Documents<'_>>;

    /// `findOne($filter)`.
    ///
    /// # Errors
    ///
    /// The driver's exceptions.
    fn find_one(&self, filter: Document) -> MongoResult<Option<Document>>;

    /// `findOneAndUpdate($filter, $update, ['sort' => $sort,
    /// 'returnDocument' => RETURN_DOCUMENT_AFTER] + $options)`.
    ///
    /// # Errors
    ///
    /// The driver's exceptions.
    fn find_one_and_update(
        &self,
        filter: Document,
        update: Document,
        sort: Document,
        options: &WriteOptions,
    ) -> MongoResult<Option<Document>>;

    /// `insertMany($documents, ['ordered' => $ordered] + $options)`.
    ///
    /// # Errors
    ///
    /// The driver's exceptions.
    fn insert_many(
        &self,
        documents: Vec<Document>,
        ordered: bool,
        options: &WriteOptions,
    ) -> MongoResult<()>;

    /// `insertOne($document, $options)`: the id of the document.
    ///
    /// # Errors
    ///
    /// The driver's exceptions.
    fn insert_one(&self, document: Document, options: &WriteOptions) -> MongoResult<ObjectId>;

    /// `updateOne($filter, $update, $options)`.
    ///
    /// # Errors
    ///
    /// The driver's exceptions.
    fn update_one(
        &self,
        filter: Document,
        update: Document,
        options: &WriteOptions,
    ) -> MongoResult<()>;
}

/// `MongoDB\Client`.
#[derive(Debug, Clone)]
pub struct Client {
    manager: Arc<Manager>,
}

impl Client {
    /// `new Client($uri)`; it connects when it is first used.
    #[must_use]
    pub fn new(uri: &str) -> Self {
        Self {
            manager: Arc::new(Manager::new(uri)),
        }
    }

    /// `new Client($uri, $uriOptions, $driverOptions)` with the transport's
    /// name in the driver's handshake.
    #[must_use]
    pub fn with_options(uri: &str, options: ClientOptions) -> Self {
        let name = "symfony-mongodb-messenger";
        Self {
            manager: Arc::new(options.manager(uri, name, env!("CARGO_PKG_VERSION"))),
        }
    }

    /// `getManager()`.
    #[must_use]
    pub const fn get_manager(&self) -> &Arc<Manager> {
        &self.manager
    }

    /// `startSession()`.
    #[must_use]
    pub fn start_session(&self) -> Arc<Session> {
        Arc::new(self.manager.start_session())
    }
}

impl ClientInterface for Client {
    fn get_collection(
        &self,
        database_name: &str,
        collection_name: &str,
    ) -> Arc<dyn CollectionInterface> {
        Arc::new(Collection::new(
            Arc::clone(&self.manager),
            database_name,
            collection_name,
        ))
    }
}

/// `$database.'.'.$collection`.
fn namespace(collection: &Collection) -> String {
    format!(
        "{}.{}",
        collection.get_database_name(),
        collection.get_collection_name()
    )
}

/// `executeBulkWrite()` with one write.
fn write(
    collection: &Collection,
    options: &WriteOptions,
    ordered: bool,
    add: impl FnOnce(&mut BulkWrite),
) -> MongoResult<symfony_php_mongodb::WriteResult> {
    let mut bulk = if ordered {
        BulkWrite::new()
    } else {
        BulkWrite::unordered()
    };
    add(&mut bulk);
    collection.get_manager().execute_bulk_write_in(
        &namespace(collection),
        &bulk,
        options.write_concern,
        options.session.as_deref(),
    )
}

/// The write options that a method without any uses.
const NO_OPTIONS: WriteOptions = WriteOptions {
    session: None,
    write_concern: WriteConcern::Default,
};

impl CollectionInterface for Collection {
    fn count_documents(&self, filter: Document) -> MongoResult<i64> {
        let sum = Document::new()
            .with("_id", 1)
            .with("n", Document::new().with("$sum", 1));
        let command = Document::new()
            .with("aggregate", self.get_collection_name())
            .with(
                "pipeline",
                vec![
                    Bson::from(Document::new().with("$match", filter)),
                    Bson::from(Document::new().with("$group", sum)),
                ],
            )
            .with("cursor", Document::new());
        let documents = self
            .get_manager()
            .execute_read_command(&self.get_database_name(), command)?;

        Ok(documents
            .first()
            .and_then(|document| document.get("n"))
            .and_then(Bson::as_i64)
            .unwrap_or_default())
    }

    fn create_index(&self, key: Document, unique: bool) -> MongoResult<String> {
        let name = key
            .fields()
            .iter()
            .map(|(field, order)| format!("{field}_{}", order.as_i64().unwrap_or_default()))
            .collect::<Vec<_>>()
            .join("_");
        let mut index = Document::new().with("key", key).with("name", name.as_str());
        if unique {
            index = index.with("unique", true);
        }
        let command = Document::new()
            .with("createIndexes", self.get_collection_name())
            .with("indexes", vec![Bson::from(index)]);
        self.get_manager()
            .execute_write_command(&self.get_database_name(), command)?;

        Ok(name)
    }

    fn delete_many(&self, filter: Document) -> MongoResult<i64> {
        write(self, &NO_OPTIONS, true, |bulk| bulk.delete(filter, false))
            .map(|result| result.deleted)
    }

    fn delete_one(&self, filter: Document, options: &WriteOptions) -> MongoResult<i64> {
        write(self, options, true, |bulk| bulk.delete(filter, true)).map(|result| result.deleted)
    }

    fn find(&self, filter: Document, limit: Option<i64>) -> MongoResult<Documents<'_>> {
        let mut command = Document::new()
            .with("find", self.get_collection_name())
            .with("filter", filter);
        if let Some(limit) = limit {
            command = command.with("limit", Bson::Int64(limit));
        }
        let cursor = self
            .get_manager()
            .cursor(&self.get_database_name(), command)?;

        Ok(Box::new(cursor))
    }

    fn find_one(&self, filter: Document) -> MongoResult<Option<Document>> {
        let documents =
            self.get_manager()
                .execute_query(&namespace(self), filter, Some(1), None)?;

        Ok(documents.into_iter().next())
    }

    fn find_one_and_update(
        &self,
        filter: Document,
        update: Document,
        sort: Document,
        options: &WriteOptions,
    ) -> MongoResult<Option<Document>> {
        let mut command = Document::new()
            .with("findAndModify", self.get_collection_name())
            .with("query", filter)
            .with("sort", sort)
            .with("update", update)
            .with("new", true);
        if options.write_concern == WriteConcern::Majority {
            command = command.with("writeConcern", Document::new().with("w", "majority"));
        }
        let reply = self
            .get_manager()
            .execute_write_command(&self.get_database_name(), command)?;

        Ok(reply.get("value").and_then(Bson::as_document).cloned())
    }

    fn insert_many(
        &self,
        documents: Vec<Document>,
        ordered: bool,
        options: &WriteOptions,
    ) -> MongoResult<()> {
        write(self, options, ordered, |bulk| {
            for document in documents {
                bulk.insert(document);
            }
        })
        .map(|_| ())
    }

    fn insert_one(&self, document: Document, options: &WriteOptions) -> MongoResult<ObjectId> {
        let id = ObjectId::new();
        let document = document.with("_id", id);

        write(self, options, true, |bulk| bulk.insert(document)).map(|_| id)
    }

    fn update_one(
        &self,
        filter: Document,
        update: Document,
        options: &WriteOptions,
    ) -> MongoResult<()> {
        write(self, options, true, |bulk| {
            bulk.update(filter, update, false);
        })
        .map(|_| ())
    }
}
