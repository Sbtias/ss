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
console.println(Interpreter.PLUS)
console.println(Interpreter.MINUS)
console.println(Interpreter.CHAR)
''')
        self.assertEqual(output.splitlines(), ["+", "-", "CHAR"])

    def test_enum_type_annotation(self):
        output = self.run_program('''
enum Direction { NORTH: "north", SOUTH }
let Direction current = Direction.NORTH
console.println(current)
''')
        self.assertEqual(output, "north")

    def test_enum_rejects_non_literal_values(self):
        with self.assertRaises(SBTError):
            Parser('let string x = "x"\nenum Bad { VALUE: x }').parse()

if __name__ == "__main__":
    unittest.main()
