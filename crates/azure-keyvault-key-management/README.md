# symfony-azure-keyvault-key-management

Port of `symfony/azure-keyvault-key-management` v8.2.0 (`6c98993e`): the client of
Azure Key Vault and Managed HSM.

MIT; Symfony source and tests copyright Fabien Potencier. No PHP source
code is used. Unofficial, not affiliated with or endorsed by Symfony or PHP.

```text
azure-keyvault://CLIENT_ID:CLIENT_SECRET@my-vault.vault.azure.net?tenant=TENANT_ID
```

- `AzureKeyVault` encrypts and wraps data keys with the algorithms of the DSN.
- `ClientCredentialsTokenProvider` gets the access token; another
  `TokenProviderInterface` can take its place.
- `AzureKeyVaultFactory` makes the client from a DSN.

Tests: `cargo test -p symfony-azure-keyvault-key-management` (a mock HTTP
client; no network).
