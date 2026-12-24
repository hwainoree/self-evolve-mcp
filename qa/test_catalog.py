import unittest,json
from pathlib import Path
from verify_catalog import validate
class Gate(unittest.TestCase):
    def setUp(self):
        self.tools=json.loads((Path(__file__).resolve().parents[1]/'src/tools/catalog.json').read_text())
    def test_catalog(self):
        validate(self.tools)
    def test_invalid(self):
        for p in [['size_mb','rate_mbps','exec'],['size_mb',0,'/'],[1,2],['+'],[1]*65,['size_mb','rate_mbps','+']]:
            bad=dict(self.tools[0],program=p)
            with self.assertRaises(ValueError):validate([bad])
    def test_duplicates(self):
        with self.assertRaises(ValueError):validate(self.tools*2)
if __name__=='__main__':unittest.main()
