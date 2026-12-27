import hashlib
import json
import os
import unittest
import urllib.error
import urllib.request


BASE = os.environ.get("RESEARCHOS_TEST_URL", "http://127.0.0.1:3000")
CSV = (
    b"date,description,amount\n"
    b"2025-01-01,Salary,100.00\n"
    b"2025-01-02,Rent,-80.00\n"
    b"2025-02-02,Rent,-80.00\n"
    b"2025-03-02,Rent,-80.00\n"
)


def request(path, data=None, headers=None):
    req = urllib.request.Request(BASE + path, data=data, headers=headers or {})
    try:
        with urllib.request.urlopen(req, timeout=5) as response:
            return response.status, response.read()
    except urllib.error.HTTPError as error:
        return error.code, error.read()


class ApiTest(unittest.TestCase):
    def test_import_analysis_and_guards(self):
        status, _ = request("/api/imports", b"date,description,amount\nbad,x,1\n", {"Content-Type": "text/csv"})
        self.assertEqual(status, 400)
        status, _ = request("/api/imports", CSV, {"Content-Type": "text/plain"})
        self.assertEqual(status, 415)
        status, _ = request("/api/imports", CSV, {"Content-Type": "text/csv", "Origin": "http://evil.example"})
        self.assertEqual(status, 403)
        status, body = request("/api/imports", CSV, {"Content-Type": "text/csv"})
        self.assertEqual(status, 201)
        evidence = json.loads(body)
        self.assertEqual(evidence["sha256"], hashlib.sha256(CSV).hexdigest())
        self.assertEqual(evidence["row_count"], 4)
        status, _ = request("/api/imports", CSV, {"Content-Type": "text/csv"})
        self.assertEqual(status, 409)

        status, body = request("/api/analysis?opening_cents=5000")
        report = json.loads(body)
        self.assertEqual(status, 200)
        self.assertEqual(report["count"], 4)
        self.assertEqual(report["gap_cents"], 14000)
        self.assertEqual(report["lowest_balance_cents"], -9000)
        self.assertEqual(report["recurring"][0]["months"], 3)
        status, body = request("/api/transactions")
        self.assertEqual(status, 200)
        self.assertTrue(all(row["import_id"] == evidence["id"] for row in json.loads(body)))
        status, body = request("/api/scenario", json.dumps({
            "income_change_percent": 10, "expense_change_percent": -50,
        }).encode(), {"Content-Type": "application/json"})
        self.assertEqual(status, 200)
        self.assertEqual(json.loads(body)["gap_cents"], 1000)
        status, _ = request("/api/scenario", b'{"income_change_percent":101,"expense_change_percent":0}', {"Content-Type": "application/json"})
        self.assertEqual(status, 400)


if __name__ == "__main__":
    unittest.main()
