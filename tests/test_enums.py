import io
import unittest
from contextlib import redirect_stdout
from sbtlang.runtime import Interpreter, Parser, SBTError

class EnumTests(unittest.TestCase):
    def run_program(self, source):
        output = io.StringIO()
        with redirect_stdout(output):
            Interpreter().run(Parser(source).parse())
        return output.getvalue().strip()

    def test_custom_and_automatic_enum_values(self):
        output = self.run_program('''
enum Interpreter {
    PLUS: "+",
    MINUS: "-",
    CHAR
}
console.println(Interpreter.PLUS);
console.println(Interpreter.MINUS);
console.println(Interpreter.CHAR);
''')
        self.assertEqual(output.splitlines(), ["+", "-", "CHAR"])

    def test_enum_type_annotation(self):
        output = self.run_program('''
enum Direction { NORTH: "north", SOUTH }
let Direction current = Direction.NORTH;
console.println(current);
''')
        self.assertEqual(output, "north")

    def test_enum_rejects_non_literal_values(self):
        with self.assertRaises(SBTError):
            Parser('let string x = "x";\nenum Bad { VALUE: x }').parse()

class TableAndFunctionTests(unittest.TestCase):
    def run_program(self, source):
        output = io.StringIO()
        with redirect_stdout(output):
            Interpreter().run(Parser(source).parse())
        return output.getvalue().strip()

    def test_lua_style_table_properties(self):
        output = self.run_program('''
let player = {};
let player.x = 2;
let player.y = 5;
console.println(player.x + player.y);
''')
        self.assertEqual(output, "7")

    def test_string_startswith_is_a_string_method(self):
        output = self.run_program('''
let string player = "SoftynScript";
console.println(player.startswith("Soft"));
''')
        self.assertEqual(output, "True")

    def test_use_builtin_module_syntax(self):
        output = self.run_program('use "math";\\nconsole.println(math.sqrt(81));')
        self.assertEqual(output, "9.0")

    def test_semicolon_is_required(self):
        with self.assertRaises(SBTError):
            Parser('let int32 value = 5').parse()

    def test_function_visibility_modifiers_parse(self):
        output = self.run_program('''
pv fn private_task(); { console.println("private"); }
pb fn public_task(); { console.println("public"); }
private_task()
public_task()
''')
        self.assertEqual(output.splitlines(), ["private", "public"])

if __name__ == "__main__":
    unittest.main()
