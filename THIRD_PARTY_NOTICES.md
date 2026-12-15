# Third-party notices

AgentVault incluye los siguientes recursos de terceros en el repositorio y en el binario:

## Geist y Geist Mono

- **Archivos**: `assets/fonts/geist/Geist-{Regular,Medium,SemiBold,Bold}.ttf`, `GeistMono-{Regular,Medium}.ttf`
- **Autor**: The Geist Project Authors (<https://github.com/vercel/geist-font>)
- **Licencia**: SIL Open Font License, Version 1.1 (`assets/fonts/geist/OFL.txt`)
- **Uso**: tipografía principal y monoespaciada de la interfaz, embebida en `agentvault.exe` y cargada en runtime con `gpui::TextSystem::add_fonts`.

## Dependencias Rust

Las dependencias de compilación (GPUI, rmcp, Argon2, XChaCha20-Poly1305, serde, etc.) se declaran en `Cargo.toml`/`Cargo.lock` y conservan sus licencias originales (Apache-2.0/MIT en su mayoría). Consulta el metadato de cada crate para el detalle.
