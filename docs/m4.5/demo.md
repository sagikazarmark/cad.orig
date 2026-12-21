# Five minutes · Rack experiments

Follow the [local build](../../README.md#local-quickstart). Keep the
same host and port. Use only trusted synthetic inputs. These are nominal
software selections; there is no physical qualification.

1. **0–1 min.** Open [the two bays](http://127.0.0.1:8785/studio/?model=modular-subrack).
   Projects → New local project. Enter **Rack experiments**, **Nominal**.
   Review storage consent. Check Saved locally.
2. **1–2.** Duplicate document → **Tight**. Close the list. Set Channel,
   Nut and Bore to **2.7 / 5.7 / 3.4** mm. Apply. Open Projects, choose
   Nominal (**2.8 / 5.9 / 3.6**), duplicate into **Loose**. Set
   **2.9 / 6.1 / 3.8** and Apply. With Loose active, click Compare beside
   Tight. Expect three differences. Check the ID suffixes for same-name
   siblings.
3. **2–3.** Close the list. Choose **Open as editable assembly**. On the
   root rail enter X = **5** and Apply. Press **Ctrl/⌘ S** and wait for
   Saved locally. Projects → Open current source. Return to the assembly;
   X should still be 5. Change Loose's Fit record, Apply, reopen the
   assembly. Its position and dimensions are independent.
4. **3–4.** After Saved locally, close the browser. Reopen
   [Studio](http://127.0.0.1:8785/studio/) in the same profile. Expect
   the assembly active and four documents. Download private backup.
5. **4–5.** In another profile choose Projects → Import project. Select
   the backup. Alternatively try the [four-document example](../../examples/rack.cadproject.json).
   Switch to Nominal → Fit coupon → Coupon ZIP. Keep editable files and
   full ZIPs private. Use [CLI list, extract and generate](format.md)
   with the actual assembly ID from your file. Expect five solids in
   the fork and four bodies in the coupon.

[Recovery](recovery.md) · [Automation](testing.md) · [Decision](decision.md)
