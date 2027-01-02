#!/usr/bin/env python3
"""Compare the game's mission and quest triggers with LandSandBoat's scripts.

    cargo run -p world-core --example trigger_list > ours.tsv
    python3 scripts/compare-triggers.py --lsb /path/to/landsandboat --ours ours.tsv --out DIR

Reads the scripts of a LandSandBoat checkout (a behaviour reference: nothing
of them is copied, only which person, area, event number, item and monster
carries a mission or a quest on) and the rows of the `trigger_list` example.
Writes four tables into DIR, a new or empty folder outside the repository:

  missing.tsv  a scene the game never plays in that area: `carries on` (it
               moves the line on there), `scene` (it is begun but moves
               nothing), `variant` (the game plays another scene of the same
               person and script), `says` (a reminder)
  who.tsv      a scene both play, begun by somebody else
  items.tsv    a quest's items or key items that the game does not ask for or
               does not give
  absent.tsv   a quest the game does not have

and prints a count for each line. A row is a place to look at, not a proof:
LandSandBoat is a reimplementation too, and the game has authored stand-ins
(docs/STATUS.md).
"""
import argparse
import collections
import re
import sys
from pathlib import Path

TOKEN = re.compile(
    r"--\[\[.*?\]\]|--[^\n]*|\[\[.*?\]\]|'(?:\\.|[^'\\])*'|\"(?:\\.|[^\"\\])*\""
    r"|0x[0-9a-fA-F]+|\d+(?:\.\d+)?|[A-Za-z_][A-Za-z_0-9]*(?:[.:][A-Za-z_][A-Za-z_0-9]*)*"
    r"|[=~<>]=|\.\.\.?|\S", re.S)
# A battlefield's own entry, win and loss scenes: the game runs those itself.
BATTLEFIELD = 32000
# What begins a scene, and whether it carries the line on.
STARTS = {
    'progressEvent': True, 'progressCutscene': True, 'priorityEvent': True,
    'event': False, 'cutscene': False, 'replaceEvent': False,
    'startEvent': False, 'startCutscene': False, 'startOptionalCutscene': False,
}
CARRIES = re.compile(r'(:|\.)(complete|begin|setVar|incrementVar|setMissionStatus|addMission|'
                     r'completeMission|addQuest|completeQuest|setCharVar|giveKeyItem|addKeyItem|'
                     r'delKeyItem|giveItem|addItem|setLocalVar|setVarBit|confirmTrade|tradeComplete)$')


def read(path):
    return path.read_text(encoding='utf-8', errors='replace')


def enum(path, name=None):
    """NAME = number rows of an enum file (or of one table of it)."""
    out = {}
    for m in re.finditer(r'^\s*([A-Z][A-Z0-9_]*)\s*=\s*(-?\d+)', read(path), re.M):
        out.setdefault(m[1], int(m[2]))
    return out


def quest_numbers(path):
    """The quest numbers of each quest log: log name -> {NAME: number}."""
    out, log = {}, None
    for line in read(path).splitlines():
        m = re.match(r'\s*\[xi\.quest\.area\[xi\.questLog\.(\w+)\]\]', line)
        if m:
            log = out.setdefault(m[1], {})
            continue
        m = re.match(r'\s*([A-Z][A-Z0-9_]*)\s*=\s*(\d+)', line)
        if m and log is not None:
            log.setdefault(m[1], int(m[2]))
    return out


def tokens(text):
    return [t for t in TOKEN.findall(text) if not t.startswith('--')]


class Script:
    """One mission's or quest's file, read by nesting only."""

    def __init__(self, path, names):
        self.path, self.names = path, names
        self.rows = []      # (zone, who, handler, event, carries)
        self.finish = collections.defaultdict(set)  # (zone, event) -> what it does
        self.asks, self.gives, self.keys = set(), set(), set()
        self.kills = set()
        self.constants = {}
        text = read(path)
        for m in re.finditer(r'^local\s+(\w+)\s*=\s*(\d+)\s*$', text, re.M):
            self.constants[m[1]] = int(m[2])
        self.tokens = tokens(text)
        self.functions = self.local_functions()
        self.walk(0, len(self.tokens), [], ())

    def value(self, token):
        if re.fullmatch(r'\d+', token):
            return int(token)
        return self.constants.get(token)

    def zone(self, token):
        m = re.fullmatch(r'xi\.zone\.(\w+)', token)
        return self.names['zone'].get(m[1]) if m else None

    def local_functions(self):
        """The file's own functions: name -> the tokens of its body."""
        t, out = self.tokens, {}
        for i in range(len(t) - 4):
            if t[i] != 'local':
                continue
            if t[i + 1] == 'function':
                name, start = t[i + 2], i + 1
            elif t[i + 2] == '=' and t[i + 3] == 'function':
                name, start = t[i + 1], i + 3
            else:
                continue
            depth, j = 0, start
            while j < len(t):
                if t[j] in ('function', 'then', 'do', 'repeat'):
                    depth += 1
                elif t[j] in ('end', 'until', 'elseif'):
                    depth -= 1
                if depth == 0:
                    break
                j += 1
            out[name] = (start + 1, j)
        return out

    def walk(self, i, n, outer, inside):
        """Tokens i to n; `outer` is the nesting they are used in, `inside` the
        file's own functions being read."""
        t = self.tokens
        stack = []          # (opener, key)
        key = None
        while i < n:
            tok = t[i]
            context = outer + [k for _, k in stack if k is not None]
            # `[key] =`, `name =` inside a table.
            if tok == '[' and i + 3 < n and t[i + 2] == ']' and t[i + 3] == '=':
                key = t[i + 1]
                i += 4
                continue
            if re.fullmatch(r'\w+', tok) and i + 1 < n and t[i + 1] == '=' and stack and stack[-1][0] == '{':
                key = tok
                i += 2
                continue
            if tok in ('function', '{', 'then', 'do', 'repeat'):
                # `elseif ... then` closes what `if ... then` opened.
                stack.append((tok, key))
                key = None
            elif tok == '}':
                while stack and stack[-1][0] != '{':
                    stack.pop()
                if stack:
                    stack.pop()
                key = None
            elif tok in ('end', 'until'):
                if stack and stack[-1][0] != '{':
                    stack.pop()
            elif tok in ('elseif', 'else'):
                if stack and stack[-1][0] == 'then':
                    stack.pop()
                if tok == 'else':
                    stack.append(('then', None))
            elif tok == ',' and stack and stack[-1][0] == '{':
                key = None
            else:
                here = context + ([key] if key is not None else [])
                own = self.functions.get(tok)
                if own and tok not in inside and t[i - 1] not in ('local', 'function') \
                        and any(self.zone(k) is not None for k in here):
                    self.walk(*own, here, inside + (tok,))
                self.token(i, here)
            i += 1

    def place(self, context):
        """The area, the person and the handler a token stands in."""
        zone, who, handler, event = None, None, None, None
        for k in context:
            z = self.zone(k)
            if z is not None:
                zone, who, handler, event = z, None, None, None
            elif k[:1] in '\'"':
                who = k[1:-1]
            elif k in ('onTrigger', 'onTrade', 'onZoneIn', 'onEventFinish', 'onEventUpdate',
                       'onMobDeath', 'onTriggerAreaEnter', 'onTriggerAreaLeave', 'afterZoneIn',
                       'onZoneOut'):
                handler = k
            elif handler in ('onEventFinish', 'onEventUpdate') and self.value(k) is not None:
                event = self.value(k)
        return zone, who, handler, event

    def token(self, i, context):
        t, tok = self.tokens, self.tokens[i]
        called = i + 1 < len(t) and t[i + 1] == '('
        name = re.split(r'[.:]', tok)[-1]
        item = re.fullmatch(r'xi\.item\.(\w+)', tok)
        keyitem = re.fullmatch(r'xi\.(?:ki|keyItem)\.(\w+)', tok)
        if not (called or item or keyitem or tok == 'return'):
            return
        zone, who, handler, event = self.place(context)
        if item:
            near = ' '.join(t[max(0, i - 14):i])
            number = self.names['item'].get(item[1])
            if number is None:
                return
            if re.search(r'trade\w*\b', near, re.I) and handler in ('onTrade', None):
                self.asks.add(number)
            elif re.search(r'(giveItem|addItem)|\bitem = (\{ )*$', near + ' ') or 'item' in context:
                self.gives.add(number)
            return
        if keyitem:
            near = ' '.join(t[max(0, i - 8):i])
            number = self.names['key'].get(keyitem[1])
            if number is not None and (re.search(r'(giveKeyItem|addKeyItem|[:.]keyItem) ', near + ' ')
                                       or 'keyItem' in context):
                self.keys.add(number)
            return
        if tok == 'return':
            # A zone-in handler returns the event's number.
            v = self.value(t[i + 1]) if i + 1 < len(t) else None
            if handler in ('onZoneIn',) and v is not None and zone is not None:
                self.rows.append((zone, '-', handler, v, True))
            return
        if name in STARTS and i + 2 < len(t):
            v = self.value(t[i + 2])
            if v is not None and zone is not None:
                self.rows.append((zone, who or '-', handler or 'onTrigger', v, STARTS[name]))
        elif event is not None and handler == 'onEventFinish' and zone is not None and CARRIES.search(tok):
            self.finish[zone, event].add(name)
        if handler == 'onMobDeath' and who and zone is not None:
            self.kills.add((zone, who))


def line_of(path):
    parts = path.parts
    i = parts.index('scripts')
    return parts[i + 1], parts[i + 2]


def quest_code(text, names):
    m = re.search(r'Quest:new\(xi\.questLog\.(\w+),\s*xi\.quest\.id\.(\w+)\.(\w+)', text)
    if not m:
        return None
    log = names['log'].get(m[1])
    number = names['quest'].get(m[1], {}).get(m[3])
    return None if log is None or number is None else (log, number)


def plain(name):
    return re.sub(r'[^a-z0-9]', '', name.lower())


def main():
    p = argparse.ArgumentParser(description=__doc__.split('\n\n')[0])
    p.add_argument('--lsb', type=Path, required=True, help='a LandSandBoat checkout')
    p.add_argument('--ours', type=Path, required=True, help="the trigger_list example's output")
    p.add_argument('--out', type=Path, required=True, help='a new or empty folder for the tables')
    a = p.parse_args()
    if a.out.exists() and any(a.out.iterdir()):
        sys.exit(f'{a.out} is not empty')
    a.out.mkdir(parents=True, exist_ok=True)
    enums = a.lsb / 'scripts/enum'
    names = {
        'zone': enum(enums / 'zone.lua'), 'item': enum(enums / 'item.lua'),
        'key': enum(enums / 'key_item.lua'), 'log': enum(enums / 'quest_log.lua'),
        'quest': quest_numbers(a.lsb / 'scripts/globals/quests.lua'),
    }
    played, who_ours = collections.defaultdict(set), collections.defaultdict(set)
    quest_items, quest_gives, quests, quest_name = (collections.defaultdict(set) for _ in range(4))
    for row in read(a.ours).splitlines():
        kind, line, at, zone, who, event, how, takes, gives = row.split('\t')
        # A second event table is numbered apart (1000: Aht Urhgan Whitegate's).
        zone = 50 if zone == '1000' else int(zone)
        if event != '-':
            played[zone, int(event)].add(line)
            if who != '-':
                who_ours[zone, int(event)].add(plain(who))
        if line.startswith('quest:'):
            quests[line].add(at)
            quest_items[line] |= {int(t.split('x')[0]) for t in takes.split(',') if re.match(r'\d+x', t)}
            quest_gives[line] |= {t for t in gives.split(',') if t != '-'}
    missing, others, items, absent = [], [], [], []
    count = collections.defaultdict(collections.Counter)
    files = sorted((a.lsb / 'scripts/missions').rglob('*.lua')) + sorted((a.lsb / 'scripts/quests').rglob('*.lua'))
    for path in files:
        group, line = line_of(path)
        label = f'{group[:-1]}:{line.removesuffix(".lua")}'
        text = read(path)
        s = Script(path, names)
        code = quest_code(text, names) if group == 'quests' else None
        ours = f'quest:{code[0]}:{code[1]}' if code else None
        c = count[label]
        c['files'] += 1
        if group == 'quests' and ours not in quests:
            c['quests not in the game'] += 1
            absent.append((label, path.stem, ours or '-'))
            continue
        seen = set()
        begun = {(r[0], r[3]) for r in s.rows}
        # A scene with no row of its own begins elsewhere (a guard's menu).
        ends = [(z, '-', 'onEventFinish', e, True) for z, e in sorted(s.finish) if (z, e) not in begun]
        # Where the game does play one of this script's scenes, by this person.
        known = {(z, w) for z, w, _, e, _ in s.rows + ends if (z, e) in played}
        for zone, who, handler, event, carries in s.rows + ends:
            if event >= BATTLEFIELD:
                continue
            if (zone, event) in seen:
                continue
            seen.add((zone, event))
            does = s.finish.get((zone, event), set())
            strong = bool(does) or carries and handler != 'onTrigger'
            c['scenes'] += 1
            if (zone, event) not in played:
                level = 'carries on' if does else 'scene' if carries else 'says'
                if level != 'says' and (zone, who) in known:
                    level = 'variant'
                c[f'missing ({level})'] += 1
                missing.append((level, label, path.stem, ours or '-', zone, who, event, handler,
                                ' '.join(sorted(does)) or '-'))
            elif strong and who != '-' and who_ours.get((zone, event)) \
                    and plain(who) not in who_ours[zone, event]:
                c['begun by another'] += 1
                others.append((label, path.stem, ours or '-', zone, event, who,
                               ' '.join(sorted(who_ours[zone, event]))))
        if ours:
            asked = s.asks - quest_items[ours]
            given = {f'{i}x' for i in s.gives} - {g.split('x')[0] + 'x' for g in quest_gives[ours]}
            if asked or given:
                c['items'] += 1
                items.append((label, path.stem, ours, ' '.join(map(str, sorted(asked))) or '-',
                              ' '.join(sorted(g[:-1] for g in given)) or '-'))
    order = {'carries on': 0, 'scene': 1, 'variant': 2, 'says': 3}
    missing.sort(key=lambda r: (order[r[0]],) + tuple(map(str, r[1:])))

    def table(name, head, rows):
        body = '\n'.join('\t'.join(map(str, r)) for r in rows)
        (a.out / name).write_text('# ' + '\t'.join(head) + '\n' + body + '\n', encoding='utf-8')
    table('missing.tsv', ('level', 'line', 'script', 'quest', 'zone', 'who', 'event', 'how', 'then'), missing)
    table('who.tsv', ('line', 'script', 'quest', 'zone', 'event', 'who', 'ours'), others)
    table('items.tsv', ('line', 'script', 'quest', 'not asked for', 'not given'), items)
    table('absent.tsv', ('line', 'script', 'quest'), absent)
    heads = ['files', 'quests not in the game', 'scenes', 'missing (carries on)', 'missing (scene)', 'missing (variant)',
             'missing (says)', 'begun by another', 'items']
    print('\t'.join(['line'] + heads))
    for label in sorted(count):
        print('\t'.join([label] + [str(count[label][h]) for h in heads]))
    print('\t'.join(['all'] + [str(sum(c[h] for c in count.values())) for h in heads]))


if __name__ == '__main__':
    main()
