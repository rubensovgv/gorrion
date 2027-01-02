import AppKit
import GorrionCore

@main
enum Main {
    @MainActor static func main() {
        setenv("GGML_METAL_NO_RESIDENCY", "1", 1)
        let args = Array(CommandLine.arguments.dropFirst())
        let deInterfaz = args.contains("--demo") || args.contains("--capturas")
        if !deInterfaz, args != ["--bienvenida"], args.contains(where: { $0.hasPrefix("--") }) {
            Task {
                if let codigo = await GorrionCLI.run(arguments: args) { exit(codigo) }
                FileHandle.standardError.write(Data("Opción desconocida\n".utf8)); exit(64)
            }
            dispatchMain()
        }
        let app = NSApplication.shared
        let delegado = AppDelegate(args: args)
        app.delegate = delegado
        app.setActivationPolicy(deInterfaz && args.contains("--capturas") ? .accessory : .regular)
        withExtendedLifetime(delegado) { app.run() }
    }
}
