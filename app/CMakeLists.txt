cmake_minimum_required(VERSION 3.24)
project(catcursor-app LANGUAGES CXX)

set(CMAKE_CXX_STANDARD 23)
set(CMAKE_CXX_STANDARD_REQUIRED ON)
set(CMAKE_AUTOMOC ON)
set(CMAKE_AUTORCC ON)

find_package(Qt6 REQUIRED COMPONENTS Core DBus Gui Widgets OpenGL Qml Quick QuickControls2 Svg)
find_package(KF6GlobalAccel REQUIRED)
find_package(KF6StatusNotifierItem REQUIRED)
find_package(PkgConfig REQUIRED)
pkg_check_modules(PULSE REQUIRED IMPORTED_TARGET libpulse libpulse-simple)

set(RUST_CORE_LIB "${CMAKE_CURRENT_SOURCE_DIR}/../target/release/libcatcursor_core.a")
if(NOT EXISTS "${RUST_CORE_LIB}")
    message(FATAL_ERROR "Rust core library not found at ${RUST_CORE_LIB}. Run 'cargo build --release' first.")
endif()

add_executable(cat-cursor
    src/main.cpp
    src/lang.cpp
    src/iconmaker.cpp
    src/avatarprovider.cpp
    src/soundengine.cpp
    src/kwinbridge.cpp
    src/catstageitem.cpp
    src/studiocontroller.cpp
    ../shared/cat2d.cpp
    src/resources.qrc
)

target_include_directories(cat-cursor PRIVATE "${CMAKE_CURRENT_SOURCE_DIR}/../shared")
target_link_options(cat-cursor PRIVATE -Wl,--gc-sections -Wl,--strip-debug)

target_link_libraries(cat-cursor
    PRIVATE
        Qt6::Core
        Qt6::DBus
        Qt6::Gui
        Qt6::Widgets
        Qt6::OpenGL
        Qt6::Qml
        Qt6::Quick
        Qt6::QuickControls2
        Qt6::Svg
        KF6::GlobalAccel
        KF6::StatusNotifierItem
        PkgConfig::PULSE
        "${RUST_CORE_LIB}"
        pthread
        dl
        m
)

install(TARGETS cat-cursor RUNTIME DESTINATION bin)
