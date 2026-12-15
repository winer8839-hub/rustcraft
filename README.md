# RustCraft Mobile — этап 1-2

Что есть: Rust-движок (wgpu + winit), тестовый мир из кубов с отсечением скрытых граней и обратных граней,
свободная камера, сенсорное управление (плавающий джойстик слева, камера справа, кнопки вверх/вниз),
счётчик FPS, Kotlin-лаунчер (PLAY / выход).

## Сборка APK без ПК (GitHub Actions)
1. Создай репозиторий на GitHub, загрузи содержимое этой папки.
2. Вкладка Actions → Build APK → Run workflow.
3. Через ~10 минут скачай артефакт `RustCraft-debug-apk`, распакуй и установи APK.

## Сборка на ПК
cargo install cargo-ndk; rustup target add aarch64-linux-android
cargo ndk -t arm64-v8a -o android/app/src/main/jniLibs build --release -p rustcraft --lib
cd android && gradle assembleDebug

## Отладка на ПК
cargo run --example desktop   (мышь = палец)
