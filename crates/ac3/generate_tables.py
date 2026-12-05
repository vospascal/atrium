"""Regenerate the bit allocation tables in src/tables.rs from the text of ATSC A/52:2018.

The standard is free from atsc.org. Convert the PDF to text with layout kept
(`pdftotext -layout A52-2018.pdf a52.txt`), then:

    python3 generate_tables.py a52.txt > generated.rs

and replace the tables at the top of src/tables.rs with the output, then run
`cargo fmt`. The asserts check the bands tile 0..253 and every hearing threshold was found.
"""
import re, sys
text = open(sys.argv[1]).read().splitlines()
def grab(start_pat, end_pat):
    s = next(i for i,l in enumerate(text) if start_pat in l and i > 3600)
    e = next(i for i in range(s+1, len(text)) if end_pat in text[i])
    return text[s+1:e]
def grid(lines, hexa):
    vals = []
    for l in lines:
        m = re.match(r'\s*A=(\d+)\s+(.*)', l)
        if m:
            vals += [int(v,16) if hexa else int(v) for v in m.group(2).split()]
    return vals
masktab = grid(grab('Table 7.13 Bin Number', 'Table 7.14'), False)
latab = grid(grab('Table 7.14 Log-Addition', 'Table 7.15'), True)
assert len(masktab) == 256 and len(latab) == 256, (len(masktab), len(latab))
hth = [[0]*50 for _ in range(3)]
for l in grab('Table 7.15 Hearing', 'Table 7.16'):
    nums = l.split()
    if len(nums) == 8 and nums[0].isdigit():
        b1, b2 = int(nums[0]), int(nums[4])
        for f in range(3):
            hth[f][b1] = int(nums[1+f],16); hth[f][b2] = int(nums[5+f],16)
bndtab = [0]*50; bndsz=[0]*50
for l in grab('Table 7.12 Banding', 'Table 7.13'):
    nums = l.split()
    if len(nums) == 6 and all(n.isdigit() for n in nums):
        for o in (0,3):
            bndtab[int(nums[o])] = int(nums[o+1]); bndsz[int(nums[o])] = int(nums[o+2])
baptab = [0]*64
for l in grab('Table 7.16 Bit Allocation Pointer', 'Table 7.17'):
    nums = l.split()
    if len(nums) == 4 and all(n.isdigit() for n in nums):
        baptab[int(nums[0])] = int(nums[1]); baptab[int(nums[2])] = int(nums[3])
for b in range(49): assert bndtab[b]+bndsz[b] == bndtab[b+1]
assert bndtab[49]+bndsz[49] == 253
assert all(h for row in hth for h in row)
def arr(name, ty, vals, per=16):
    out = f"pub(crate) const {name}: [{ty}; {len(vals)}] = [\n"
    for i in range(0, len(vals), per):
        out += "    " + ", ".join(str(v) for v in vals[i:i+per]) + ",\n"
    return out + "];\n"
print("// Generated from ATSC A/52:2018 Tables 7.12 to 7.16 by generate_tables.py reading the")
print("// standard's text; the tests below spot-check entries against the printed tables.\n")
print("/// The first bin of each of the 50 bands (Table 7.12); band 49 ends at bin 253.")
print(arr("BAND_START", "u16", bndtab))
print("/// The band each bin belongs to (Table 7.13).")
print(arr("BAND_OF_BIN", "u8", masktab, 20))
print("/// The log-addition table (Table 7.14).")
print(arr("LOG_ADD", "i16", latab))
print("/// The hearing threshold per band at 48 kHz (Table 7.15, fscod 0).")
print(arr("HEARING_THRESHOLD_48K", "i16", hth[0]))
print("/// The bit allocation pointer for each (psd - mask) >> 5 (Table 7.16).")
print(arr("BAP", "u8", baptab, 32))
