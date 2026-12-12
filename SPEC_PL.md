# Projekt: Terminalowy Launcher Gier (roboczo: `game-tui`)

## Cel
Lekki, natywny launcher gier w terminalu (TUI) dla systemu Linux. Agreguje wyłącznie **zainstalowane** gry ze Steam, Lutris i Heroic Games Launcher w jedną, szybką listę z wyszukiwarką i uruchamia je w tle bez otwierania głównych okien tych aplikacji.

## Stos technologiczny
- Język: Rust (edition 2021/2024)
- TUI: `ratatui` + `crossterm`
- Konfiguracja: deklaratywny plik `~/.config/game-tui/config.toml` (`serde` + `toml`)
- Odczyt baz: prosty parser VDF/ACF (Steam), `rusqlite` w trybie read-only (Lutris), `serde_json` (Heroic)

## Źródła danych (wyłącznie lokalne, read-only)
1. **Steam**
   - Ścieżka bazowa: `~/.local/share/Steam/steamapps/` (konfigurowalna w `config.toml`)
   - Odczyt `libraryfolders.vdf` w celu znalezienia wszystkich dysków/bibliotek
   - Parsowanie `appmanifest_*.acf` (pola: `appid`, `name`, `StateFlags` z flagą zainstalowania)
   - Odfiltrowanie wpisów niebędących grami (np. Proton, Steam Linux Runtime, Steamworks Common Redistributables)
   - Uruchamianie: `steam -silent -applaunch <appid>`
2. **Lutris**
   - Baza SQLite: `~/.local/share/lutris/pga.db` (otwierana w trybie read-only)
   - Zapytanie z tabeli `games` gdzie `installed = 1` (`id`, `name`, `slug`, `runner`)
   - Uruchamianie: `lutris lutris:rungameid/<id>`
3. **Heroic**
   - Katalog konfiguracji: `~/.config/heroic/` (lub ścieżka z `config.toml`)
   - Pliki JSON zainstalowanych gier: Epic (`legendaryConfig/legendary/installed.json`), GOG (`gog_store/installed.json`), Amazon (`nile_config/nile/installed.json`), Sideload (`sideload_apps/library.json`)
   - Uruchamianie: `heroic --no-gui heroic://launch/<runner>/<app_name>`

## Wspólny model danych
Każde źródło implementuje wspólny trait `GameSource` zwracający `Vec<Game>`:
- `id: String`
- `title: String`
- `source: SourceKind` (`Steam` | `Lutris` | `Heroic`)
- `launch_args: Vec<String>` (lub docelowe polecenie uruchomienia)

## Zakres MVP (Wersja 0.1)
- Skanowanie zainstalowanych gier ze skonfigurowanych źródeł przy starcie.
- Minimalistyczny interfejs TUI obsługiwany klawiaturą (`j`/`k` lub strzałki, `/` filtrowanie w locie, `Tab` filtrowanie po źródle, `Enter` uruchomienie gry, `q` wyjście).
- Uruchamianie gry jako niezależnego procesu w tle (`detached`, `stdout`/`stderr` wyciszone) z opcjonalnym zamknięciem TUI po starcie gry (ustawiane w `config.toml`).
- Obsługa `config.toml` (ścieżki do launcherów, lista ukrytych ID/nazw, zachowanie po uruchomieniu gry).

## Poza zakresem MVP (NIE implementujemy na tym etapie)
- Pobieranie, instalowanie i aktualizowanie gier.
- Integracja ze Steam Web API ani logowanie do kont.
- Wyświetlanie okładek/grafik w terminalu.
- Zarządzanie prefixami Protona/Wine.