//! Which of the user's commits undo a task's work, and which only go on from it (T-D2-26 to 36, 40, 41, 65 and 66).

use crate::repo::*;

/// T-D2-26: every hunk of the task is put back, however the user did it.
#[test]
fn t26_the_work_was_undone() {
    let (p0, p1, o0, o1) = (p0(), p1(), o0(), o1());
    let crlf = |tree: &Tree| {
        let text = String::from_utf8(tree.0[PRICE].clone()).expect("text");
        tree.with(PRICE, text.replace('\n', "\r\n"))
    };
    let beside = p0
        .swap(PRICE, "of items)", "of items ?? [])")
        .swap(PRICE, "EUR", "USD");
    let cafe = "docs/naïve café.md";
    let note = |line: &str| Tree::of(cafe, format!("# Notes\n{line}\nend\n"));
    let bare = |line: &str| Tree::of("last.txt", format!("one\n{line}"));
    let (long, other) = ("the first of two sentences", "another sentence altogether");
    let find = o0.swap(ORDER, "return db.find(id);", "return db.findOne(id);");
    let upsert = o0.swap(ORDER, "db.insert(order);", "db.upsert(order);");
    let mut all = rows([
        ("a, b", &p0, &p1, p0.clone(), UNDONE),
        ("d", &p0, &p1, beside, UNDONE),
        (
            "f",
            &p0,
            &p1,
            p0.swap(PRICE, H4[0], &format!("{}  ", H4[0])),
            UNDONE,
        ),
        ("h", &o0, &o1, o0.clone(), UNDONE),
        ("i", &note(long), &note(other), note(long), UNDONE),
        ("j", &bare(long), &bare(other), bare(long), UNDONE),
        ("k", &o0, &o1, find, UNDONE),
        ("l", &o0, &o1, upsert, NONE),
    ]);
    let mut e = Row::new("e", &crlf(&p0), &crlf(&p1)).user(&crlf(&p0));
    (e.jobs[0].before, e.jobs[0].after) = (Some(p0), p1);
    all.push(e.want(UNDONE));
    judge("d26", all);
}

/// T-D2-27: one hunk put back is enough when its lines are long enough.
#[test]
fn t27_one_hunk_put_back() {
    let (p0, p1) = (p0(), p1());
    let at = |four: &str, six: &str| Tree::of(PRICE, price(four, six));
    let third = "  return round(sum, currency);";
    let mut all = rows([
        ("a", &p0, &p1, at(H4[0], H6[1]), OLD_LINES),
        ("b", &p0, &p1, at(H4[1], H6[0]), NONE),
        ("c", &p0, &p1, at(H4[0], H6[1]), OLD_LINES),
        ("d", &p0, &p1, at(H4[0], third), OLD_LINES),
        ("e", &p0, &p1, at("    sum += item.price", H6[1]), NONE),
    ]);
    all[2] = all[2].clone().user(&p0);
    judge("d27", all);
}

fn notes(lines: &[&str]) -> String {
    lines
        .iter()
        .map(|line| format!("{line} note line\n"))
        .collect()
}

/// T-D2-28: new lines taken out are undone work only when they didn't go somewhere else.
#[test]
fn t28_new_files_and_new_lines() {
    let (o0, o1) = (o0(), o1());
    let base = Tree::of("README.md", "# readme\n");
    let disc = base.with(DISCOUNT, DISC);
    let moved = |to: &str, text: &str| base.with(to, text);
    let cut = DISC.match_indices('\n').nth(3).expect("line 4").0 + 1;
    let split = base
        .with("src/a.ts", &DISC[..cut])
        .with("src/b.ts", &DISC[cut..]);
    let check = |body: &str| {
        o0.with(
            "src/check.ts",
            format!("function check(order: Order) {{\n{body}}}\n"),
        )
    };
    let deeper: String = INS.lines().map(|line| format!("    {line}\n")).collect();
    let in_class = format!("class Check {{\n    run(order: Order) {{\n{deeper}    }}\n}}\n");
    let two = "  if (order.items.length === 0) {\n    return;\n  }\n";
    let four = ["first", "second", "third", "fourth"];
    let made = base.with("notes.md", notes(&four));
    let kept = |n: usize| base.with("README.md", format!("# readme\n{}", notes(&four[..n])));
    let renamed = Tree::of("src/orders.ts", order(INS));
    judge(
        "d28",
        rows([
            ("a", &base, &disc, base.clone(), UNDONE),
            (
                "b",
                &base,
                &disc,
                moved("src/pricing/discount.ts", DISC),
                NONE,
            ),
            (
                "c",
                &base,
                &disc,
                moved("src/pricing/discount.ts", &DISC.replace("0.5", "0.6")),
                NONE,
            ),
            ("d", &base, &disc, split, NONE),
            (
                "e",
                &base,
                &disc,
                moved(DISCOUNT, &DISC.replace('\n', "\r\n")),
                NONE,
            ),
            ("f", &o0, &o1, check(INS), NONE),
            ("g", &o0, &o1, o0.with("src/check.ts", in_class), NONE),
            ("h", &o0, &o1, check(two), NONE),
            ("i", &o0, &o1, check("    return;\n"), UNDONE),
            ("j", &base, &made, kept(2), NONE),
            ("k", &base, &made, kept(1), UNDONE),
            ("l", &o0, &o1, renamed, NONE),
        ]),
    );
}

/// T-D2-29: a user who goes on from the work, or lays it out anew, didn't undo it.
#[test]
fn t29_the_user_went_on() {
    let (p0, p1, o0, o1) = (p0(), p1(), o0(), o1());
    let text = price(H4[1], H6[1]);
    let indented: String = text.lines().map(|line| format!("    {line}\n")).collect();
    let totals = Tree::of("src/totals.ts", text.replace("EUR", "USD"));
    let rewritten =
        "  if (isEmpty(order)) {\n    log.info(\"nothing to save\");\n    return false;\n  }\n";
    let four = "    sum += item.price * (item.quantity ?? 1);";
    judge(
        "d29",
        rows([
            ("a", &p0, &p1, Tree::of(PRICE, indented), NONE),
            (
                "b",
                &p0,
                &p1,
                Tree::of(PRICE, text.replace('\n', "\r\n")),
                NONE,
            ),
            ("c", &p0, &p1, totals, NONE),
            ("d", &o0, &o1, o1.swap(ORDER, "log.warn", "log.info"), NONE),
            ("e", &o0, &o1, Tree::of(ORDER, order(rewritten)), NONE),
            ("f", &p0, &p1, Tree::of(PRICE, price(four, H6[1])), NONE),
        ]),
    );
}

/// T-D2-30: new lines with others in their place were rewritten, not taken out.
#[test]
fn t30_replaced_not_removed() {
    let (o0, o1) = (o0(), o1());
    let deeper: String = INS.lines().map(|line| format!("  {line}\n")).collect();
    let whole: String = order(INS)
        .lines()
        .map(|line| format!("    {line}\n"))
        .collect();
    let pair =
        |name: &str| format!("  const {name} = toRow(order);\n  {name}.savedAt = Date.now();\n");
    let long = "  const total = computeTotal(order.items, order.discount);\n";
    let split = "  const total = computeTotal(\n    order.items,\n    order.discount,\n  );\n";
    let at = |middle: &str| Tree::of(ORDER, order(middle));
    let disc = Tree::of(DISCOUNT, DISC);
    let short = Tree::of(DISCOUNT, "export const discount = (t: number) => t;\n");
    judge(
        "d30",
        rows([
            ("a", &o0, &o1, at(&deeper), NONE),
            ("b", &o0, &o1, Tree::of(ORDER, whole), NONE),
            ("c", &o0, &at(&pair("row")), at(&pair("record")), NONE),
            ("d", &o0, &o1, at("  assertNotEmpty(order.items);\n"), NONE),
            ("e", &o0, &at(long), at(split), NONE),
            (
                "f",
                &Tree::of("a.txt", "a\n"),
                &disc.with("a.txt", "a\n"),
                short.with("a.txt", "a\n"),
                NONE,
            ),
            ("g", &o0, &o1, at("  );\n"), UNDONE),
            ("g brace", &o0, &o1, at("  }\n"), NONE),
            ("g empty", &o0, &o1, at("\n"), UNDONE),
        ]),
    );
}

/// T-D2-31: a change of layout alone is no work to undo.
#[test]
fn t31_only_layout() {
    let body = |step: &str, call: &str| {
        Tree::of(
            "src/a.py",
            format!("def run():\n{step}{call}()\n{step}second_step()\n"),
        )
    };
    let line = |text: &str| Tree::of("a.ts", format!("start();\n{text}\nend();\n"));
    let (spaced, tidy) = (line("fn( first,second )"), line("fn(first, second)"));
    let (two, one) = (line("if (a)\n{"), line("if (a) {"));
    let (four, less) = (body("    ", "first_step"), body("  ", "first_step"));
    let plain = Tree::of("a.ts", "start();\nend();\n");
    judge(
        "d31",
        rows([
            ("a", &four, &less, four.clone(), NONE),
            ("b", &spaced, &tidy, spaced.clone(), NONE),
            ("c", &four, &body("  ", "first_stage"), four.clone(), UNDONE),
            ("d", &two, &one, two.clone(), NONE),
            ("e braces", &plain, &line("{\n}\n"), plain.clone(), NONE),
            ("e empty", &plain, &line("\n\n"), plain.clone(), NONE),
        ]),
    );
}

/// Bytes git and svapna take for a picture; `n` makes each one different.
fn png(n: u8) -> Vec<u8> {
    let mut bytes = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR\n@@ -1 +1 @@\n\0".to_vec();
    bytes.extend(b"0123456789012345678901234567890123456789 1797328800\n");
    bytes.extend((0..200_u8).map(|b| b.wrapping_mul(7).wrapping_add(n)));
    bytes
}

/// T-D2-32: a task with no hunk left to compare never has evidence.
#[test]
fn t32_no_hunk_to_compare() {
    let text = "the first of three lines\nthe second of three lines\nthe third of three lines\n";
    let base = Tree::of("a.txt", text).with("b.txt", "b\n");
    let other = |tree: &Tree| tree.swap("a.txt", "the second", "not the second");
    let of = |text: String| base.with("a.txt", text);
    let spaces = of(text.replace('\n', "  \n"));
    let crlf = of(text.replace('\n', "\r\n"));
    let no_end = of(text.trim_end().to_owned());
    let picture = base.with("a.png", png(1));
    let init = base.with("__init__.py", "");
    let three = "one more line of text\nand a second line of text\nand a third line of text\n";
    let both = base.with("a.png", png(1)).with("c.txt", three);
    let mut all = rows([
        ("a", &base, &spaces, other(&spaces), NONE),
        ("b", &base, &crlf, other(&crlf), NONE),
        ("c", &base, &no_end, other(&no_end), NONE),
        ("d", &base, &picture, other(&picture), NONE),
        ("e", &base, &init, other(&init), NONE),
        ("f", &base, &both, picture.clone(), UNDONE),
    ]);
    let gone = [&spaces, &crlf, &no_end].map(|after| (after, base.without("a.txt")));
    for (after, u2) in gone
        .into_iter()
        .chain([(&picture, base.clone()), (&init, base.clone())])
    {
        all.push(Row::new("deleted", &base, after).user(&u2));
        all.push(Row::new("undone", &base, after).user(&base));
    }
    judge("d32", all);
}

/// T-D2-33: a hunk that fits two places says nothing.
#[test]
fn t33_more_than_one_place() {
    let app = |two: &str, six: &str| {
        Tree::of(
            "app.toml",
            format!("[a]\ntimeout_seconds = {two}\nx = 1\n\n[b]\ntimeout_seconds = {six}\ny = 1\n"),
        )
    };
    let twice = |middle: &str| {
        Tree::of(
            "two.ts",
            format!(
                "function a() {{\n{middle}  one();\n}}\n\nfunction b() {{\n{middle}  two();\n}}\n"
            ),
        )
    };
    let (o0, o1) = (o0(), o1());
    let airy = o1
        .swap(
            ORDER,
            "  db.insert(order);\n}\n",
            "  db.insert(order);\n\n}\n",
        )
        .swap(
            ORDER,
            "  return db.find(id);\n",
            "  return db.find(id);\n\n",
        );
    judge(
        "d33",
        rows([
            (
                "a",
                &app("30", "30"),
                &app("90", "30"),
                app("30", "30"),
                UNDONE,
            ),
            (
                "b",
                &app("30", "90"),
                &app("90", "90"),
                app("30", "30"),
                NONE,
            ),
            (
                "c",
                &app("30", "30"),
                &app("90", "90"),
                app("30", "30"),
                NONE,
            ),
            ("d", &twice(""), &twice(INS), twice(""), NONE),
            ("e", &o0, &airy, o0.clone(), UNDONE),
        ]),
    );
}

/// T-D2-34: 12 letters or digits on each side make a hunk one to be sure of, 11 don't.
#[test]
fn t34_long_enough_to_be_sure() {
    let two = |one: &str, other: &str| {
        Tree::of(
            "a.ts",
            format!("start();\n{one}\nmiddle();\n{other}\nend();\n"),
        )
    };
    let one = |line: &str| Tree::of("b.cfg", format!("[a]\n{line}\n[b]\n"));
    let none = Tree::of("b.cfg", "[a]\n[b]\n");
    let (x, y) = ("the other line of old", "the other line of new");
    let (eleven, eleven_new) = ("sum += itm.price;", "sum += itm.price * itm.quantity;");
    let (item, item2) = ("sum += item.price;", "sum += item.price * item.quantity;");
    let (n, u) = ("return null;", "return undefined;");
    let (n2, u2) = (
        "throw new NotFoundError(id);",
        "throw new EmptyListError();",
    );
    let (debug, log) = (one("logger.debug(state);"), one("log();"));
    judge(
        "d34",
        rows([
            (
                "a",
                &two(eleven, x),
                &two(eleven_new, y),
                two(eleven, y),
                NONE,
            ),
            ("b", &two(item, x), &two(item2, y), two(item, y), OLD_LINES),
            ("c", &two(n, u), &two(n2, u2), two(n, u2), NONE),
            ("d", &two(n, u), &two(n2, u2), two(n, u), UNDONE),
            (
                "e",
                &one("debug = true"),
                &one("debug = false"),
                one("debug = true"),
                NONE,
            ),
            (
                "f",
                &one("enable_new_checkout = true"),
                &one("enable_new_checkout = false"),
                one("enable_new_checkout = true"),
                UNDONE,
            ),
            ("g", &debug, &none, debug.clone(), UNDONE),
            ("h", &log, &none, log.clone(), NONE),
            ("i", &none, &debug, none.clone(), UNDONE),
            (
                "j",
                &one("заголовок один"),
                &one("заголовок другой"),
                one("заголовок один"),
                UNDONE,
            ),
        ]),
    );
}

/// T-D2-35: new lines gone with a larger piece count while the piece holds no more than twice their lines, or the task made the whole file.
#[test]
fn t35_a_larger_piece() {
    let (o0, o1) = (o0().with("a.txt", "a\n"), o1().with("a.txt", "a\n"));
    let load = "export function load(id: string) {\n  return db.find(id);\n}\n";
    let only_load = o0.with(ORDER, load);
    let audited = |tree: &Tree| {
        tree.swap(
            ORDER,
            "  db.insert(order);\n",
            "  db.insert(order);\n  audit.write(order.id);\n",
        )
    };
    let base = Tree::of("a.txt", "a\n");
    let disc = base.with(DISCOUNT, DISC);
    let more: String = (0..6)
        .map(|n| format!("export const RATE_{n} = 0.{n};\n"))
        .collect();
    let grown = base.with(DISCOUNT, format!("{DISC}{more}"));
    let middle = disc.swap(DISCOUNT, "  if (rate", "  audit.write(code);\n  if (rate");
    let moved = base.with("src/orders/save.ts", order(INS).replace(load, ""));
    let mut all = rows([
        ("a", &o0, &o1, only_load.clone(), UNDONE),
        ("b", &audited(&o0), &audited(&o1), only_load, NONE),
        ("c", &o0, &o1, base.clone(), NONE),
        ("f", &o0, &o1, moved, NONE),
    ]);
    all.push(
        Row::new("d", &base, &disc)
            .user(&grown)
            .user(&base)
            .want(UNDONE),
    );
    all.push(Row::new("e", &base, &disc).user(&middle).user(&base));
    judge("d35", all);
}

/// T-D2-36: lines the task moved itself and that go back are no lines the user moved.
#[test]
fn t36_a_task_that_moved_code() {
    let moved =
        "\nexport function toCents(value: number) {\n  return Math.round(value * 100);\n}\n";
    let (a, money) = ("const first = 1;\n", "const second = 2;\n");
    let at = |in_a: &str, in_money: &str| {
        Tree::of("src/a.ts", format!("{a}{in_a}"))
            .with("src/money.ts", format!("{money}{in_money}"))
    };
    let (before, after) = (at(moved, ""), at("", moved));
    judge(
        "d36",
        rows([
            ("a", &before, &after, before.clone(), UNDONE),
            (
                "b",
                &before,
                &after,
                at("", "").with("src/cents.ts", moved),
                NONE,
            ),
            (
                "c",
                &before,
                &after,
                before.with("src/cents.ts", moved),
                NONE,
            ),
        ]),
    );
}

/// T-D2-40: each task is judged by its own hunks, whoever's commit they are in.
#[test]
fn t40_two_tasks_in_one_commit() {
    let at = |four: &str, six: &str| Tree::of(PRICE, price(four, six));
    let second = "2026-12-14T09:30:00Z";
    let (p0, p1, four) = (p0(), p1(), at(H4[1], H6[0]));
    let line = "    sum += lineTotal(item);";
    let (total, metrics) = (at(line, H6[0]), "  metrics.count(\"orders\");\n");
    let (o0, o1) = (o0(), o1());
    let o2 = Tree::of(ORDER, order(&format!("{INS}{metrics}")));
    // Both tasks land on C0, before the user's first commit.
    let both = |name: &str, [start, one, two]: [&Tree; 3]| {
        let row = Row::new(name, start, one).then(one, two, second);
        row.edit(|row| {
            row.jobs[1].brought = Some(("2026-12-14T09:30:05Z".to_owned(), 0));
            row.commits[1].tree = two.clone();
        })
    };
    let one_by_one = |name: &str| {
        let row = both(name, [&p0, &four, &total]);
        row.edit(|row| row.commits[1].tree = four.clone())
            .user(&total)
            .user(&four)
    };
    judge(
        "d40",
        vec![
            both("a", [&p0, &four, &p1]).user(&p0).want(UNDONE),
            both("b", [&p0, &four, &p1])
                .user(&at(H4[0], H6[1]))
                .want(UNDONE),
            both("c", [&p0, &four, &total]).user(&p0),
            one_by_one("d").edit(|row| row.jobs[1].want = UNDONE),
            one_by_one("e")
                .user(&p0)
                .want(UNDONE)
                .edit(|row| row.jobs[1].want = UNDONE),
            both("f", [&o0, &o1, &o2]).user(&o0).want(UNDONE),
        ],
    );
}

/// T-D2-41 a to h: what svapna's own later task did, the user's commit of it doesn't say again.
#[test]
fn t41_svapnas_own_later_task() {
    let at = |four: &str, six: &str| Tree::of(PRICE, price(four, six));
    let (p0, p1) = (p0(), p1());
    let (back4, back6) = (at(H4[0], H6[1]), at(H4[1], H6[0]));
    let second = "2026-12-15T08:00:00Z";
    let with = |name: &str, two: &Tree| Row::new(name, &p0, &p1).then(&p1, two, second);
    judge(
        "d41",
        vec![
            with("a", &p0).user(&p0),
            with("b", &p0).edit(|row| row.job().chat = 1).user(&p0),
            with("c", &back4).user(&p0),
            with("d", &back6).user(&back6).user(&p0).want(OLD_LINES),
            with("e", &p0)
                .user(&p0)
                .user(&p1)
                .edit(|row| row.jobs[1].want = UNDONE),
            with("f", &p0)
                .edit(|row| {
                    row.job().how = "discarded";
                    row.job().brought = None;
                })
                .user(&p0)
                .want(UNDONE),
            with("g", &p0)
                .edit(|row| {
                    row.job().chat = 1;
                    row.job().project = 1;
                    row.job().brought = None;
                })
                .user(&p0)
                .want(UNDONE),
            with("h", &p0)
                .edit(|row| row.job().brought = None)
                .user(&p0)
                .want(UNDONE),
        ],
    );
}

/// T-D2-41 i: a later task whose files came only after the user's commit had no part in it.
#[test]
fn t41_i_a_later_task_brought_back_too_late() {
    let (p0, p1) = (p0(), p1());
    let row = Row::new("i", &p0, &p1).then(&p1, &p0, "2026-12-15T08:00:00Z");
    let late = Some(("2026-12-15T12:00:00Z".to_owned(), 1));
    judge(
        "d41i",
        vec![
            row.edit(|row| row.job().brought = late)
                .user(&p0)
                .want(UNDONE),
        ],
    );
}

/// T-D2-65: a formatter that joins or splits lines with the same words says nothing.
#[test]
fn t65_a_formatter_that_moves_line_ends() {
    let at = |text: &str| Tree::of("a.ts", format!("start();\n{text}\nend();\n"));
    let (joined, apart) = (
        "  if (order.items.length === 0) {",
        "  if (order.items.length === 0)\n  {",
    );
    let one = "const total = computeTotal(order.items, order.discount);";
    let four = |name: &str| {
        at(&format!(
            "const total = {name}(\n  order.items,\n  order.discount\n);"
        ))
    };
    judge(
        "d65",
        rows([
            ("a", &at(joined), &at(apart), at(joined), NONE),
            ("b", &at(one), &four("computeTotal"), at(one), NONE),
            ("c", &at(one), &four("computeSum"), at(one), UNDONE),
        ]),
    );
}

/// T-D2-66: a binary file counts neither for nor against, and its bytes decide, not an attribute.
#[test]
fn t66_binary_files() {
    let words = |a: &str, b: &str| format!("start\n{a}\nmiddle\n{b}\nend\n");
    let (old, new) = (
        words("the first old line", "the second old line"),
        words("a first line that is new", "a second line that is new"),
    );
    let base = Tree::of("a.png", png(1)).with("a.txt", &old);
    let far: String = "0123456789 abcdef\n".repeat(500);
    let late = |line: &str| Tree::of("late.dat", format!("{far}{line}\nodd \0 line\n"));
    let marked = |text: &str| Tree::of(".gitattributes", "*.txt binary\n").with("a.txt", text);
    judge(
        "d66",
        rows([
            ("a", &base, &base.with("a.png", png(2)), base.clone(), NONE),
            (
                "b",
                &base,
                &base.with("a.png", png(2)).with("a.txt", &new),
                base.clone(),
                UNDONE,
            ),
            (
                "c",
                &p0().with("a.png", png(1)),
                &p1().with("a.png", png(1)),
                p0().with("a.png", png(3)),
                UNDONE,
            ),
            (
                "d",
                &late("the old text of a line"),
                &late("the new text of a line"),
                late("the old text of a line"),
                UNDONE,
            ),
            ("e", &marked(&old), &marked(&new), marked(&old), UNDONE),
        ]),
    );
}
