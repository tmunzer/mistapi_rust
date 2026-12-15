import json
from pathlib import Path
import unittest

from generate import generate


class GeneratorTests(unittest.TestCase):
    def setUp(self):
        path = Path(__file__).resolve().parents[1] / "course/labs/openapi-mini.json"
        self.spec = json.loads(path.read_bytes())
        self.item = next(iter(self.spec["paths"].values()))

    def render(self):
        return generate(json.dumps(self.spec).encode())

    def test_inheritance_and_override(self):
        self.item["parameters"].append({"in": "query", "name": "page", "required": True})
        source, count = self.render()
        self.assertEqual(count, 1)
        self.assertIn("fn list_org_sites(&self, org_id: &str)", source)
        self.assertIn("`limit`, `page`", source)
        self.assertNotIn("(required)", source)

    def test_collision(self):
        self.item["post"] = dict(self.item["get"], operationId="list_org_sites")
        with self.assertRaises(ValueError):
            self.render()

    def test_missing_path_argument(self):
        self.item["parameters"] = []
        with self.assertRaises(ValueError):
            self.render()

    def test_unknown_media(self):
        self.item["get"]["requestBody"] = {"content": {"text/xml": {}}}
        with self.assertRaises(ValueError):
            self.render()

    def test_repeated_path_parameter(self):
        self.spec["paths"] = {"/api/v1/orgs/{org_id}/stats/{org_id}": self.item}
        source, _ = self.render()
        self.assertIn("fn list_org_sites(&self, org_id: &str)", source)
        self.assertIn("&[org_id, org_id]", source)
