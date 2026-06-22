// Windows 배포 시 콘솔 창 숨기기
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    athat2_lib::run();
}
