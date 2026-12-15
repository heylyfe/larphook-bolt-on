"""Print every part with its slot, price and changes, and flag balance problems.

    py -3 tools/balance_check.py
    python3 tools/balance_check.py    (Linux)

Two flags:

  better-for-less  the part is at least as good as another part in the same slot
                   on every stat and cheaper (or the same price), and better
                   somewhere. That part makes the other one pointless.
  price-spread     the most expensive part in the slot costs more than twice the
                   cheapest one and has no drawback at all.

"Better" follows the stat directions the mod uses: recoil, spread, aim time,
reload and noise are better low; damage, rate, range, capacity, move and pen are
better high. Zoom is a matter of taste, so zoom never decides a comparison.
Cosmetic parts (charm, paint) change no stat, so they are listed but skipped.

A part with a tag or a conditional effect is skipped too: its worth is a job the
stat sheet cannot show (a light in the dark, a steady rest when braced, a beam
for hip fire), so a plain-stat comparison would call it a loss.
"""

import json
import collections
import sys
from pathlib import Path

CATALOGUE = Path(__file__).resolve().parent / "bolt-on-gui" / "catalogue.json"

HIGH = {"damage", "rate", "range", "capacity", "move", "pen"}
LOW = {"recoil", "spread", "ads", "reload", "noise"}


def better(a, b, field):
    """Is a better than b on this field? True, False, or None when they are equal."""
    if a == b:
        return None
    return a > b if field in HIGH else a < b


def compare(one, two):
    """Is `one` at least as good as `two` everywhere, and better somewhere?"""
    fields = set(one["effect"]) | set(two["effect"])
    fields.discard("zoom")
    if not fields:
        return False
    better_somewhere = False
    for field in fields:
        left = one["effect"].get(field, 0)
        right = two["effect"].get(field, 0)
        result = better(left, right, field)
        if result is False:
            return False
        if result is True:
            better_somewhere = True
    return better_somewhere


with CATALOGUE.open(encoding="utf-8") as handle:
    data = json.load(handle)
items = data["items"]
slots = data["slots"]

problems = []
print(f"{'slot':<12} {'part':<24} {'price':>6}  changes")
print("-" * 78)
for slot in slots:
    group = [item for item in items if item["slot"] == slot]
    for item in group:
        changes = ", ".join(
            f"{field} {'+' if value > 0 else ''}{value}"
            for field, value in sorted(item["effect"].items())
            if field != "rounds"
        )
        tag = " (default)" if item.get("default") else ""
        print(f"{slot:<12} {item['id']:<24} {item['price']:>6}  {changes or 'no stat change'}{tag}")
    print()

for slot in slots:
    group = [item for item in items if item["slot"] == slot]
    real = [
        item
        for item in group
        if not item.get("cosmetic") and not item.get("tags") and not item.get("conditional")
    ]
    for one in real:
        for two in real:
            if one is two:
                continue
            if compare(one, two) and (one["price"] < two["price"] or (
                one["price"] == two["price"] and one["id"] < two["id"]
            )):
                problems.append(
                    f"better-for-less {slot}: {one['id']} ({one['price']}) is at least as good as "
                    f"{two['id']} ({two['price']}) on every stat"
                )

    real = [item for item in real if not item.get("default")]
    real = [item for item in real if item["price"] > 0]
    if real:
        cheapest = min(real, key=lambda item: item["price"])
        best = max(real, key=lambda item: item["price"])
        drawback = any(
            better(value, 0, field) is False and field not in ("zoom",)
            for field, value in best["effect"].items()
        )
        if best["price"] > 2 * cheapest["price"] and not drawback:
            problems.append(
                f"price-spread {slot}: {best['id']} costs {best['price']} and "
                f"{cheapest['id']} costs {cheapest['price']}, and it has no drawback"
            )

print("flags")
if not problems:
    print("  none")
for line in problems:
    print("  " + line)
print()
print("slots", {slot: sum(1 for item in items if item["slot"] == slot) for slot in slots})
if problems:
    sys.exit(1)
