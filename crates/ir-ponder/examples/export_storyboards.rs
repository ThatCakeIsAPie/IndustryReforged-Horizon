use ir_ponder::all_storyboards;
use std::fs;
use std::path::Path;

fn main() {
    let out_dir = Path::new("mod/data/industry_reforged/ponder");
    fs::create_dir_all(out_dir).expect("create ponder data directory");
    let boards = all_storyboards();
    for board in &boards {
        let path = out_dir.join(format!("{}.json", board.id));
        let json = board.to_json_pretty().expect("serialize storyboard");
        fs::write(&path, format!("{json}\n")).expect("write storyboard json");
    }
    println!(
        "Exported {} Ponder storyboards to {}",
        boards.len(),
        out_dir.display()
    );
}
