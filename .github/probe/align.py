# For each frame offset of the released binary, find the same code in the rebuilt binary
# (searching nearby for the 24 bytes before the return address) and print the rebuilt offset.
import sys
rel = open(sys.argv[1], 'rb').read()
own = open(sys.argv[2], 'rb').read()
for off in map(int, sys.argv[3:]):
    found = None
    for width in (24, 16, 12):
        needle = rel[off - width:off + 8]
        lo = max(0, off - 400000)
        hits = []
        i = own.find(needle, lo, off + 400000)
        while i != -1 and len(hits) < 3:
            hits.append(i + width)
            i = own.find(needle, i + 1, off + 400000)
        if len(hits) == 1:
            found = hits[0]
            break
    print(off, found if found is not None else 'none')
