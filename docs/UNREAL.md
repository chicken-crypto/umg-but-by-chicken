# Как перенести игру на Unreal Engine 5

Это не «конвертация», а пересборка: логика и ощущения из Rust-версии переносятся, ассеты берутся новые.

## 1. Проект
- UE 5.4+ → шаблон **First Person** → **C++** (не Blueprint-only: мувмент удобнее и быстрее писать в коде).
- Плагины: Enhanced Input (включён), Niagara, Mass AI (для орды), Common UI.

## 2. Движение (главное в игре)
Создайте свой `UMomentumMovementComponent : UCharacterMovementComponent` и перенесите из `src/player.rs`:

| Что | Значения из Rust-версии |
|---|---|
| бег / присед | 13 / 5 м/с (в UE ×100 см/с) |
| гравитация, прыжок | 34 м/с², 11.5 м/с |
| койот / буфер прыжка / окно банихопа | 0.12 / 0.14 / 0.14 с |
| дэш | 38 м/с, 0.17 с, 2 заряда |
| wallrun | до 1.7 с, скорость ≥ 16 м/с, лучи вбок 0.8 м |
| крюки | дальность 75 м, подтяг 46 м/с², 2 слота |

Переопределяйте `PhysWalking/PhysFalling` и добавляйте свои режимы через `CustomMovementMode` (Slide, WallRun, Hook). Сохранение скорости при приземлении — отключите трение на кадре банихопа (`bBrakingFrictionSeparatedFromGroundFriction`).

## 3. Графика «как в AAA»
- **Lumen** (GI + отражения) и **Virtual Shadow Maps** — включены в Project Settings → Rendering.
- **Небо и день/ночь:** актёры `SkyAtmosphere`, `VolumetricCloud`, `ExponentialHeightFog`, `DirectionalLight` (Atmosphere Sun Light) + `SkyLight` (Real Time Capture). Готовый `Ultra Dynamic Sky` с Fab даёт смену суток из коробки; либо свой Blueprint: вращайте `DirectionalLight` по часам, как `sun_direction()` в `src/sky.rs`.
- **Руки как в Roblox, но тонкие:** отдельный `SkeletalMesh` рук + `First Person FOV` и `First Person Scale` на меше (Details → First Person). Так руки не растягиваются при FOV 120–160.
- **FOV 120–160:** `CameraComponent::FieldOfView` из настроек; в UE FOV горизонтальный, как и в Rust-версии.
- **Модели:** MetaHuman или персонажи с Fab/Mixamo вместо «кубиков».

## 4. Враги и экшен
- Враги — `ACharacter` + `AIController` + **Behavior Tree** (chase / melee / throw / fuse). Для 100+ врагов — **Mass Entity**.
- Выстрелы — `LineTraceByChannel` (хедшот = `Physical Material`/кость головы).
- Эффекты — **Niagara**: искры, дым, взрывы, трассеры (Ribbon), гибы через **Chaos Destruction / Ragdoll**.
- Хит-стоп и замедление — `SetGlobalTimeDilation`; тряска — `UCameraShakeBase`.

## 5. Мобильная сборка
Lumen и VSM на Android **не работают**. Для телефона: Project Settings → Platforms → Android → **Vulkan**, **Mobile Forward Shading**, **Mobile HDR**, статическое освещение (Lightmass), `r.Mobile.AllowDitheredLODTransition 0`. Графика будет заметно проще, чем на ПК — планируйте два профиля качества.
Сборка: Platforms → Android → *Package Project* (нужны Android Studio + NDK из Epic-гайда для вашей версии UE).

## 6. Порядок работ
1. Мувмент и камера (без графики) → 2. арена из BSP/кубов → 3. оружие и враги → 4. HUD (UMG) → 5. свет и небо → 6. полировка и профайлинг (`stat unit`, `stat gpu`).
