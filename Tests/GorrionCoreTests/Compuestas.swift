import Testing

@testable import GorrionCore

@Test func compuestas() {
  let terms = [
    "Claude Code", "Papelink", "Musiksbox", "Supabase", "Klaviyo", "Etxeberria", "commiteado",
    "pusheando", "Notion", "Cursor", "Meta", "Kie", "Ram", "skill",
  ].map { DictionaryTerm(term: $0) }
  for sample in [
    "Golpeó el clavillo con un martillo. Creo que aquí hay un gran cambio.",
    "La noción de cursos y gráficos es mi meta. Estamos comentando el compromiso de los estudiantes.",
    "Ayer estuve paseando, buscando materiales y comparando resultados de la competición.",
    "The cloud code is open source. Cloud computing and cloud cover are different.",
    "Mastering basic skills requires commitment, patience and practice. The student committed the changes.",
    "Use the cursor to select the graphics and close the window. These documents describe the database.",
  ] { #expect(Words.correct(sample, terms, fillers: false).0 == sample) }
  #expect(
    Words.correct("Ayer vi a Victoria en casa", [.init(term: "VICTORIA")], fillers: false).0
      == "Ayer vi a Victoria en casa")
  #expect(Words.correct("Abre CloudCode.", terms, fillers: false).0 == "Abre Claude Code.")
}
