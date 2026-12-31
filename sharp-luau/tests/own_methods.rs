//! What the functions of a class in the same script give and need.

fn errors(source: &str) -> Vec<(u32, String)> {
    let lines = |at: u32| source[..at as usize].matches('\n').count() as u32 + 1;
    sharp_luau::lint::check_errors(source.as_bytes())
        .into_iter()
        .map(|found| (lines(found.span.start), found.message))
        .collect()
}

fn is_wrong(source: &str, line: u32, says: &str) {
    let all = errors(source);
    assert!(matches!(&all[..], [(at, message)] if *at == line && message.contains(says)), "{all:?} in {source}");
}

fn is_right(source: &str) {
    assert_eq!(errors(source), [], "{source}");
}

const CART: &str = "local Cart = {}\nCart.__index = Cart\nfunction Cart.new(owner)\n\treturn setmetatable({ owner = owner, count = 0 }, Cart)\nend\n";

fn cart(rest: &str) -> String {
    format!("{CART}{rest}\nreturn Cart")
}

#[test]
fn a_function_of_the_object_that_gives_nothing() {
    let make = "function Cart:make()\n\tself.count += 1\nend\nfunction Cart:open()\n\tlocal made = self:make()\n\tprint(made.name)\nend";
    is_wrong(&cart(make), 11, "'made' is always nil here");
    is_right(&cart(&make.replace("self.count += 1", "return self.owner")));
    // Whoever builds on this class writes it.
    is_right(&cart(&make.replace("self.count += 1", "")));
    is_right(&cart(&make.replace("self.count += 1", "error(\"not written yet\")")));
    is_right(&cart(&make.replace("self.count += 1", "warn(\"not written yet\")")));
    // The object can have its own.
    is_right(&cart(&format!("{make}\nfunction Cart:change(make)\n\tself.make = make\nend")));
}

#[test]
fn a_function_that_is_called_without_its_object() {
    let sell = "function Cart:sell(count)\n\tself.count += count\nend\n";
    is_wrong(&cart(&format!("{sell}local cart = Cart.new()\ncart.sell(5)")), 10, "write ':' instead of '.'");
    is_wrong(&cart(&format!("{sell}local cart = Cart.new()\ncart.sell()")), 10, "write ':' instead of '.'");
    is_right(&cart(&format!("{sell}local cart = Cart.new()\ncart:sell(5)\ncart.sell(cart, 5)")));
    // It doesn't use the object.
    is_right(&cart("function Cart:sell(count)\n\tprint(count)\nend\nlocal cart = Cart.new()\ncart.sell(5)"));
}

#[test]
fn a_text_instead_of_the_object() {
    let tell = |body: &str| {
        cart(&format!("function Cart:open(name)\n\t{body}\nend\nlocal cart = Cart.new()\ncart.open(\"main\")"))
    };
    is_wrong(&tell("self:tell(name)"), 10, "write ':' instead of '.'");
    is_wrong(&tell("print(self.owner.Name, name)"), 10, "write ':' instead of '.'");
    is_wrong(&tell("print(self.count + 1, name)"), 10, "write ':' instead of '.'");
    // A text has these, or nothing goes wrong.
    is_right(&tell("print(self:upper(), name)"));
    is_right(&tell("print(self.owner, name)"));
}

#[test]
fn a_table_for_a_function_of_roblox() {
    is_wrong("local seen = {}\nfor _, one in workspace:GetDescendants() do\n\tif workspace:IsAncestorOf(seen) then continue end\n\ttable.insert(seen, one)\nend\nreturn seen", 3, "this is a table");
}

#[test]
fn a_function_that_is_handed_over_without_its_object() {
    let class = "function Cart:item()\n\treturn self.items[1]\nend\nfunction Cart:list(read)\n\tlocal first = read()\n\tif first then return { first } end\nend\n";
    is_wrong(
        &cart(&format!("{class}function Cart:all()\n\treturn self:list(self.item)\nend")),
        14,
        "to keep the object",
    );
    is_right(&cart(&format!("{class}function Cart:all()\n\treturn self:list(function() return self:item() end)\nend")));
    // It gets the object, or it isn't certain that it is called.
    let class = class.replace("read()", "read(self)");
    is_right(&cart(&format!("{class}function Cart:all()\n\treturn self:list(self.item)\nend")));
    let class = class.replace("read(self)", "self.first or read()");
    is_right(&cart(&format!("{class}function Cart:all()\n\treturn self:list(self.item)\nend")));
}

#[test]
fn a_function_in_pcall_without_its_object() {
    let save = |call: &str| {
        cart(&format!("function Cart:save(key)\n\tself.count += 1\n\tprint(key)\nend\nfunction Cart:go()\n\tprint(pcall({call}))\nend"))
    };
    is_wrong(&save("self.save, \"main\""), 11, "to keep the object");
    is_wrong(&save("self.save"), 11, "to keep the object");
    is_right(&save("self.save, self, \"main\""));
    is_right(&save("self.save, select(1, self, key)"));
    // Somebody wants to see that it fails.
    is_right("local function add(a, b)\n\treturn a + b\nend\nassert(not pcall(add, 1, nil))");

    let get = |call: &str| {
        format!("local store = game:GetService(\"DataStoreService\"):GetDataStore(\"main\")\nreturn pcall({call})")
    };
    is_wrong(&get("store.GetAsync, \"key\""), 2, "'GetAsync' needs its object");
    is_right(&get("store.GetAsync, store, \"key\""));
    is_right(&get("function() return store:GetAsync(\"key\") end"));
}

#[test]
fn a_function_with_the_name_of_an_event() {
    let jump = "function Cart:jump()\n\tself.jump:Fire()\nend";
    is_wrong(&cart(jump), 7, "'jump' is the function from line 6");
    is_right(&cart(&format!("{jump}\nfunction Cart:start(event)\n\tself.jump = event\nend")));
    is_right(&cart(&jump.replace("self.jump:", "self.jumped:")));
}
