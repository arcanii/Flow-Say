# Writes Python jieba's posseg model (MIT) as plain lines for flow-say-zh:
# start, trans, emit and chars, each float as Python's repr writes it.
import sys
from jieba.posseg.char_state_tab import P as chars
from jieba.posseg.prob_start import P as start
from jieba.posseg.prob_trans import P as trans
from jieba.posseg.prob_emit import P as emit

def name(state):
    pos, tag = state
    assert pos in 'BMES' and tag and tag.isascii() and ' ' not in tag, state
    return pos + tag

def char(c):
    assert len(c) == 1 and not c.isspace(), repr(c)
    return c

out = open(sys.argv[1], 'w', encoding='utf-8', newline='\n')
out.write("# jieba 0.42.1's model for words' parts of speech (jieba/posseg, MIT),\n")
out.write("# written as lines by flow-say: start <state> <log p>; trans <from> [<to> <log p>];\n")
out.write("# emit <state> <char> <log p>; chars <char> <state>... A state is B, M, E or S and a tag.\n")
for s in sorted(start):
    out.write(f"start {name(s)} {start[s]!r}\n")
for s in sorted(trans):
    if not trans[s]:
        out.write(f"trans {name(s)}\n")
    for t in sorted(trans[s]):
        out.write(f"trans {name(s)} {name(t)} {trans[s][t]!r}\n")
for s in sorted(emit):
    for c in sorted(emit[s]):
        out.write(f"emit {name(s)} {char(c)} {emit[s][c]!r}\n")
for c in sorted(chars):
    out.write(f"chars {char(c)} {' '.join(name(s) for s in chars[c])}\n")
print(len(start), len(trans), sum(len(v) for v in emit.values()), len(chars), set(start) == set(trans), set(emit) <= set(trans))
