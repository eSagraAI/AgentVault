# Third-party notices

AgentVault incluye los siguientes recursos de terceros en el repositorio y en el binario:

## Geist y Geist Mono

- **Archivos**: `assets/fonts/geist/Geist-{Regular,Medium,SemiBold,Bold}.ttf`, `GeistMono-{Regular,Medium}.ttf`
- **Autor**: The Geist Project Authors (<https://github.com/vercel/geist-font>)
- **Licencia**: SIL Open Font License, Version 1.1 (`assets/fonts/geist/OFL.txt`)
- **Uso**: tipografía principal y monoespaciada de la interfaz, embebida en `agentvault.exe` y cargada en runtime con `gpui::TextSystem::add_fonts`.

## Wordlist BIP-39 (inglés)

- **Archivo**: `crates/av-core/src/data/bip39-english.txt` (2048 palabras)
- **Origen**: BIP-39, Bitcoin Improvement Proposals (`https://github.com/bitcoin/bips/blob/master/bip-0039/english.txt`, consultado 2026-12-15)
- **Autores**: Marek Palatinus, Pavol Rusnak, Aaron Voisine, Sean Bowe
- **Licencia**: MIT (según la especificación BIP-39)
- **Uso**: generación de passphrases en `av-core::generator::generate_passphrase`.

## Dependencias Rust

Las dependencias de compilación (GPUI, rmcp, Argon2, XChaCha20-Poly1305, serde, csv, hmac, sha1, sha2, interprocess, rpassword, etc.) se declaran en `Cargo.toml`/`Cargo.lock` y conservan sus licencias originales (Apache-2.0/MIT en su mayoría). Consulta el metadato de cada crate para el detalle.

## Licencia del proyecto

AgentVault se distribuye bajo licencia MIT; consulta `LICENSE`.
