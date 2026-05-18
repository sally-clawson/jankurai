# Mobile Storage Fixture

Client-side storage keys named after credentials, tokens, sessions, or PII
are an exfiltration prompt. Migrate the value to a secure store
(Keychain on iOS, Keystore + EncryptedSharedPreferences on Android,
expo-secure-store on React Native) or rename the key to a non-sensitive
identifier before audit.
