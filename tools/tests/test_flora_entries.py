"""Checks which code counts as belonging to a plant. Run from `tools/` with
`uv run python -m unittest discover tests`."""

import unittest

from procgena_tools.flora.entries import read_source

NAMES = frozenset({"Dog Rose", "Japanese Rose", "Salal"})


def plant(code: str, name: str = "Dog Rose") -> list[tuple[str, frozenset[str]]]:
    return read_source(code, NAMES).plants.get(name, [])


class Entries(unittest.TestCase):
    def test_a_match_arm_ends_with_its_own_block(self):
        arms = 'match n { "Dog Rose" => Leaf { width: %s }, "Salal" => Leaf { width: %s }, _ => X }'
        self.assertEqual(plant(arms % (1, 2)), plant(arms % (1, 3)))
        self.assertNotEqual(plant(arms % (1, 2)), plant(arms % (4, 2)))

    def test_plants_that_share_an_arm_do_not_affect_each_other(self):
        alone = plant('match n { "Dog Rose" => ROSE, _ => X }')
        shared = plant('match n { "Japanese Rose" | "Dog Rose" => ROSE, _ => X }')
        self.assertEqual(alone, shared)

    def test_a_loop_over_a_list_counts_its_own_row_and_the_body(self):
        loop = 'fn f() { for (s, w) in [("Dog Rose", %s), ("Salal", %s)] { set(s, %s); } }'
        self.assertEqual(plant(loop % (1, 2, 3)), plant(loop % (1, 9, 3)))
        self.assertNotEqual(plant(loop % (1, 2, 3)), plant(loop % (9, 2, 3)))
        self.assertNotEqual(plant(loop % (1, 2, 3)), plant(loop % (1, 2, 9)))

    def test_statements_that_change_a_plants_variable_count(self):
        code = 'fn f() { let p = &mut d["Dog Rose"]; other(); p["width"] = json!(%s); }'
        self.assertNotEqual(plant(code % 1), plant(code % 2))

    def test_statements_that_only_check_for_a_plant_are_kept_apart(self):
        code = 'fn f() { let rose = n == "Dog Rose"; let k = if rose { 1 } else { %s }; }'
        first, second = (read_source(code % k, NAMES) for k in (1, 2))
        self.assertEqual(first.plants, second.plants)
        self.assertNotEqual(first.nearby, second.nearby)

    def test_constants_are_found_with_the_constants_they_use(self):
        code = 'const BASE: u32 = 1; const ROSE: u32 = BASE; fn f() { match n { "Dog Rose" => ROSE, _ => 0 } }'
        source = read_source(code, NAMES)
        self.assertEqual(source.plants["Dog Rose"][0][1], {"ROSE"})
        self.assertEqual(source.constants["ROSE"][1], {"BASE"})

    def test_comments_layout_and_tests_do_not_count(self):
        plain = 'match n { "Dog Rose" => 1, _ => 0 }'
        noisy = '// "Dog Rose"\nmatch n {\n  /* pink */ "Dog Rose"\n => 1, _ => 0 }\n#[cfg(test)] mod tests { fn t() { f("Dog Rose") } }'
        self.assertEqual(plant(plain), plant(noisy))


if __name__ == "__main__":
    unittest.main()
