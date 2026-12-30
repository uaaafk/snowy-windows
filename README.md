# SnowyWindows

[Читать по-русски](#русский)

SnowyWindows adds falling snow to the Windows desktop. Snow piles up on the tops of open windows and falls off when you move them. The taskbar stays clear.

[Download SnowyWindows.exe](https://github.com/uaaafk/snowy-windows/releases/latest)

## Run

Open the EXE. No installer is needed. Left-click the snowflake in the system tray to open the settings; right-click it and select «Закрыть» (Close) to quit.

The settings are in Russian for now. You can change snowfall intensity, melting speed, wind and whether snow falls behind windows. There are options to pause snow, clear it, start with Windows and pause automatically in fullscreen apps.

The release is a 64-bit Windows executable. It is not code-signed, so Windows may display a warning.

## Build from source

Install Rust with the `x86_64-pc-windows-msvc` toolchain, Visual Studio C++ Build Tools and the Windows SDK. Run these commands from the repository:

```powershell
cargo test --locked --release
cargo build --locked --release
```

The EXE is at `target/release/snowy-windows.exe`.

## Русский

SnowyWindows добавляет снегопад на рабочий стол Windows. Снег скапливается на верхних границах окон и осыпается при их перемещении. Панель задач остаётся свободной.

[Скачать SnowyWindows.exe](https://github.com/uaaafk/snowy-windows/releases/latest)

### Запуск

Установка не нужна, достаточно запустить EXE. Левый клик по снежинке в трее открывает настройки, правый клик и пункт «Закрыть» завершают работу приложения.

В настройках можно менять интенсивность снегопада, скорость таяния, включать ветер и выбирать, будет ли снег падать за окнами. Есть пауза, очистка снега, автозапуск и автоматическая пауза в полноэкранных приложениях.

Сборка рассчитана на 64-битную Windows. EXE не подписан, поэтому при запуске может появиться предупреждение Windows.

### Сборка

Понадобятся Rust с инструментами `x86_64-pc-windows-msvc`, Visual Studio C++ Build Tools и Windows SDK. В папке репозитория выполни:

```powershell
cargo test --locked --release
cargo build --locked --release
```

Готовый EXE будет в `target/release/snowy-windows.exe`.
