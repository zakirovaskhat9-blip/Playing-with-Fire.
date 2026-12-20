// Client data only. Coordinates never enter the AI prompt.
fn minecraft_request(t: &str) -> Option<String> {
    let q=t.trim().trim_end_matches(['.', '!', '?']).to_lowercase();
    for prefix in ["/mc ","майнкрафт ","майнкрафт, ","майн ","minecraft ","minecraft, "] {
        if let Some(task)=q.strip_prefix(prefix) {
            return Some(task.trim().to_owned());
        }
    }
    None
}
fn game_dir() -> Option<PathBuf> {
    std::env::var_os("LOCALAPPDATA").map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local/share")))
        .map(|p| p.join("PlayingWithFire"))
}
fn game_position(row:&[&str]) -> Option<[f64;3]> {
    let point:[f64;3]=[row.get(1)?.parse().ok()?,row.get(2)?.parse().ok()?,row.get(3)?.parse().ok()?];
    point.iter().all(|v| v.is_finite() && v.abs()<=31_000_000.).then_some(point)
}
fn minecraft_answer(task:&str) -> Option<String> {
    let dir=game_dir()?;
    let path=dir.join("minecraft.state");
    let info=path.metadata().ok()?;
    if info.len()>4096 || info.modified().ok()?.elapsed().ok()? > Duration::from_secs(3) {return None;}
    let data=fs::read_to_string(path).ok()?;
    let mut lines=data.lines();
    let (session,mode)=lines.next()?.split_once(' ')?;
    let own=lines.next()?.split_whitespace().collect::<Vec<_>>();
    if own.first()!=Some(&"self") {return None;}
    let pos=game_position(&own)?;
    let mut output=format!("Игрок • X {}  Y {}  Z {}",pos[0],pos[1],pos[2]);
    let look=matches!(task,"повернись к предмету"|"посмотри на предмет"|"look at item");
    if look && mode!="solo" {return Some("Поворот доступен только в одиночном мире без доступа по сети.".into());}
    for l in lines {
        let row:Vec<_>=l.split_whitespace().collect();
        let kind=match *row.first()? {
            "mob"=>"Враждебный моб","item"=>"Предмет","player"=>"Другой игрок",
            "arrow"=>"Снаряд","block"=>"Блок под прицелом",_=>continue,
        };
        let p=game_position(&row)?;
        if look && row[0]=="item" {
            let id=row.get(5)?.parse::<i32>().ok()?;
            fs::write(dir.join("minecraft.look"),format!("{session} item {id}")).ok()?;
            return Some("Передал запрос на поворот к предмету. Подтверждение появится в игре.".into());
        }
        let d=(p[0]-pos[0]).hypot(p[1]-pos[1]).hypot(p[2]-pos[2]);
        output.push_str(&format!("\n{kind} {} • {}  {}  {} • {d:.1} бл.",row.get(4)?,p[0],p[1],p[2]));
    }
    if look {return Some("В поле зрения нет доступного предмета.".into());}
    Some(output)
}
#[test]
fn game_commands() {
    assert_eq!(minecraft_request("Майнкрафт, координаты!").as_deref(),Some("координаты"));
    assert!(minecraft_request("Открой Minecraft").is_none());
    assert_eq!(game_position(&["self","-1","64","2"]),Some([-1.,64.,2.]));
    assert!(game_position(&["self","NaN","0","0"]).is_none());
}
