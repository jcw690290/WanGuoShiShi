// Embedded release artifacts. Building the client does not require a guest toolchain.
pub fn install(catalog: &mut wgss_wasm::Catalog) -> anyhow::Result<()> {
    let packages: [&[u8]; 5] = [
        include_bytes!("packages/calendar.wgss-plugin"),
        include_bytes!("packages/world.wgss-plugin"),
        include_bytes!("packages/ai.wgss-plugin"),
        include_bytes!("packages/population.wgss-plugin"),
        include_bytes!("packages/ui.wgss-plugin"),
    ];
    for bytes in packages {
        catalog.install(bytes)?;
    }
    Ok(())
}
