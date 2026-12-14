# Куда что класть

## 1. Репозиторий на GitHub
Название репозитория: `umg-but-by-chicken` (GitHub не принимает пробелы и заменяет их дефисами).

Распакуйте `umg-rs.zip` и загрузите **всё содержимое папки `umg-rs/`** в корень репозитория
(включая скрытую папку `.github/` — в ней сборка APK). В корне должны лежать `Cargo.toml`, `Cargo.lock`, `src/`, `assets/`, `android/`, `.github/`.

Дальше: **Actions → Build Android APK → Run workflow**. APK появится в «Artifacts» (`umg-rs-apk`).

## 2. Файлы, которые вы можете заменять
| Что | Куда | Примечание |
|---|---|---|
| Шрифт интерфейса (Comic Neue) | `assets/fonts/ComicNeue-Bold.ttf`, `ComicNeue-Regular.ttf` | Вшиваются в игру при сборке. Нужен шрифт с кириллицей — замените файлы (то же имя). |
| Шрифт Bages 3D (необязательный) | `assets/fonts/Bages-ExtrudeRight.otf` | Заменяйте файл **с тем же именем** — он вшивается в игру при сборке (`include_bytes!` в `src/gfx.rs`). Другое имя → поправьте путь в `gfx.rs`. |
| Запасной шрифт (цифры, русский) | `assets/fonts/DejaVuSans.ttf`, `DejaVuSans-Bold.ttf` | Можно заменить на любой TTF с кириллицей. |
| Иконка приложения | `android/app/src/main/res/mipmap-*/ic_launcher.png` | 48/72/96/144/192 px (mdpi…xxxhdpi). |
| Название приложения | `android/app/src/main/AndroidManifest.xml` → `android:label` | |
| Имя пакета | `android/app/build.gradle` (`namespace`, `applicationId`) и папка `android/app/src/main/java/com/umgrs/game/` | |
| Подпись релиза | GitHub → Settings → Secrets: `UMG_KEYSTORE_BASE64`, `UMG_KEYSTORE_PASSWORD`, `UMG_KEY_ALIAS`, `UMG_KEY_PASSWORD` | Без секретов APK подписывается отладочным ключом (ставится на телефон, но не для Google Play). |

## 3. Где игра хранит ваши настройки
Файл `settings.cfg` (текст, можно править вручную) и `best.txt` (рекорд):
- ПК: `~/.umg_rs/` (Windows: рядом с `%USERPROFILE%\.umg_rs`)
- Android: внутренняя папка приложения (доступна только игре; сбросить — «Очистить данные» в настройках Android)
- Лог вылета: `crash.log` в той же папке.

В `settings.cfg`: `style=roblox|real`, `fov=`, `bind.jump=K:Space` (клавиши `K:KeyW`, кнопки мыши `M:Left`), `tl.fire=0.9140,0.6810,1.00` (положение X, Y в долях экрана и масштаб кнопки). Удалите файл — всё вернётся к значениям по умолчанию.

## 4. Локальная сборка
- ПК: `cargo run --release`
- APK: см. раздел «APK локально» в README (нужны Android SDK + NDK, `cargo-ndk`).

## 5. Ассеты карты и оружия
| Что | Где |
|---|---|
| 3D-модели (АК, стена, лестница, ролик, фонарь) | `assets/models/*.bin` (свой простой формат; описан в `mesh_from_bin` в `src/gfx.rs`) |
| Текстуры моделей и карты | `assets/tex/*.jpg` (замена — тем же именем и размером) |
| Звуки АК | `assets/audio/ak_shot1..3.ogg`, `ak_tail.ogg` |
| Иконки меню (telegram/discord/github/совет дня) | `assets/ui/*.png` |
| Раскладка карты | `src/world.rs` |
| Шейдер bodycam | `src/shaders/bodycam.wesl` |
| Скин/достижения/монеты (сохранение) | `progress.cfg` рядом с `settings.cfg` |
