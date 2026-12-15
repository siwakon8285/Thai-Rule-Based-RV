use std::io::{self, BufRead};
use thai_rule_based_rv::{Engine, Session};

fn main() -> io::Result<()> {
    let engine = Engine::default();
    let mut session = Session::default();
    let mut debug = false;
    for line in io::stdin().lock().lines() {
        let line = line?;
        match line.trim() {
            "/exit" => break,
            "/reset" => {
                session.reset();
                println!("ล้างข้อมูลแล้ว");
            }
            "/debug" => {
                debug = !debug;
                println!("debug = {debug}");
            }
            _ => {
                let result = engine.turn(&mut session, &line);
                println!("{}", result.response);
                if debug {
                    println!("{result:#?}");
                }
            }
        }
    }
    Ok(())
}
