@AGENTS.md

## Claude Code'a Özel Notlar

- Skill'ler proje içinde `.agents/skills/` altında tutulur (Claude Code için ayrı kopya gerekirse buradan referans ver).
- `graphify-out/` `.gitignore` içindedir; bilgi grafiği ve wiki yerel olarak tutulur.
- Graphify git hook'ları (`post-commit`, `post-checkout`, `post-merge`, `post-rewrite`) ve `.gitattributes` merge driver kurulu.
