# Roadmapa wdrożenia

Zasada: realizujemy jeden etap naraz. Każdy etap kończy się działającym `cargo check` / `cargo run` oraz commitem w Gicie.

- [ ] **Etap 0: Szkielet projektu i model danych**
  Inicjalizacja projektu Cargo, struktura katalogów (`src/model.rs`, `src/config.rs`, `src/sources/`, `src/launcher.rs`, `src/ui.rs`), definicja `Game`, `SourceKind`, traitu `GameSource` oraz wczytywanie podstawowego `config.toml` z sensownymi domyślnymi wartościami.

- [ ] **Etap 1: Moduł Steam (bez TUI — test w CLI)**
  Implementacja `SteamSource`: czytanie `libraryfolders.vdf`, parsowanie `appmanifest_*.acf`, odfiltrowanie Protonów/runtime'ów. Na tym etapie `main.rs` po prostu wypisuje listę znalezionych gier w terminalu (`println!`), żeby łatwo zweryfikować parser.

- [ ] **Etap 2: Moduł Lutris i Heroic (nadal test w CLI)**
  Osobna implementacja `LutrisSource` (SQLite read-only) oraz `HeroicSource` (JSON-y). Brakujący launcher na dysku nie może powodować błędu — ma po prostu zwrócić pustą listę.

- [ ] **Etap 3: Mechanizm uruchamiania gier (`launcher.rs`)**
  Funkcja odpalająca wybraną grę jako odpięty proces w tle (`Command::new` z wyciszonym `stdin/stdout/stderr`), testowana na po jednej grze z każdego źródła (weryfikacja, że nie wyskakuje główne okno Steama/Lutrisa/Heroic).

- [ ] **Etap 4: Interfejs TUI (Ratatui)**
  Podpięcie listy gier do Ratatui: nawigacja klawiaturą, pasek wyszukiwania (`/`), przełączanie filtra źródła (`Tab`), uruchamianie pod `Enter`, czyste wyjście pod `q`.

- [ ] **Etap 5: Szlif i ergonomia**
  Ukrywanie niechcianych wpisów w `config.toml`, zapamiętywanie ostatnio uruchamianych gier / sortowanie, obsługa braku `config.toml` przy pierwszym starcie.