cmake_minimum_required(VERSION 3.24)
project(kwin_effect_catcursor LANGUAGES CXX)

set(CMAKE_CXX_STANDARD 23)
set(CMAKE_CXX_STANDARD_REQUIRED ON)
set(CMAKE_AUTOMOC ON)
set(CMAKE_AUTORCC ON)
list(APPEND CMAKE_AUTOMOC_MACRO_NAMES
    "KWIN_EFFECT_FACTORY"
    "KWIN_EFFECT_FACTORY_ENABLED"
    "KWIN_EFFECT_FACTORY_SUPPORTED"
    "KWIN_EFFECT_FACTORY_SUPPORTED_ENABLED"
)

find_package(ECM 6.0 REQUIRED NO_MODULE)
set(CMAKE_MODULE_PATH ${ECM_MODULE_PATH})

include(KDEInstallDirs)
include(KDECMakeSettings)
include(KDECompilerSettings NO_POLICY_SCOPE)

find_package(Qt6 REQUIRED COMPONENTS Core DBus Gui Widgets)
find_package(KF6 REQUIRED COMPONENTS Config CoreAddons WindowSystem)
find_package(KWin REQUIRED)

set(RUST_CORE_LIB "${CMAKE_CURRENT_SOURCE_DIR}/../../../target/release/libcatcursor_core.a")
if(NOT EXISTS "${RUST_CORE_LIB}")
    message(FATAL_ERROR "Rust core library not found at ${RUST_CORE_LIB}. Run 'cargo build --release' first.")
endif()

kcoreaddons_add_plugin(catcursor_effect
    INSTALL_NAMESPACE "kwin/effects/plugins"
    SOURCES
        src/main.cpp
        src/catcursoreffect.cpp
        src/cat2d.cpp
        src/shaders.qrc
)

target_include_directories(catcursor_effect PRIVATE
    "${CMAKE_CURRENT_SOURCE_DIR}/src"
    "${CMAKE_CURRENT_SOURCE_DIR}/../../../crates/catcursor-core/include"
)
target_link_options(catcursor_effect PRIVATE -Wl,--gc-sections -Wl,--strip-debug)

target_link_libraries(catcursor_effect
    PRIVATE
        KWin::kwin
        Qt6::Core
        Qt6::DBus
        Qt6::Gui
        "${RUST_CORE_LIB}"
        pthread
        dl
        m
)
