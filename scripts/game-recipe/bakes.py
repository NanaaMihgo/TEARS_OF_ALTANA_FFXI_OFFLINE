# Turns every scripts/game-recipe/*.bakes table into build steps (loaded by
# scripts/build-game.py, which provides step, recipe_lines, ROOT and RECIPE).
#
# A .bakes row is: output <TAB> env <TAB> tool <TAB> arguments
#   output   the file's path in the package; a leading ~ marks an
#            intermediate that later rows read but the package does not ship,
#            a leading ? a feature the game runs without: if the tool fails
#            the file is left out with an `off` compat row (Step soft=)
#   env      FFXI_DATA_DIR when the tool reads the install from that
#            variable, - when it takes the install as an argument or not at all
#   tool     a cargo example (or `viewer`)
#   arguments  split on spaces; {install} is the install, {out} the file to
#            write, {pkg}/<path> a file written by an earlier row, and
#            {zone-weather-areas} the area ids of the engine's weather table
# The group of a row's step is the table's name (effects.bakes -> effects).

WEATHER_TABLE = 'crates/world-core/content/weather/zone-weather.tsv'


def weather_areas():
    ids = []
    for line in (ROOT / WEATHER_TABLE).read_text(encoding='utf-8').splitlines():
        if line.strip() and not line.startswith('#'):
            ids.append(line.split('\t')[0])
    return ids[1:] if ids and not ids[0].isdigit() else ids


def bake_step(group, output, env_mode, tool, arguments, producers):
    soft = output.startswith('?')
    output = output.lstrip('?')
    intermediate = output.startswith('~')
    path = output.lstrip('~')
    name = f'{group}:{path}'
    words = arguments.split()
    deps, inputs = [], []
    for word in words:
        if word.startswith('{pkg}/'):
            dep = producers.get(word[len('{pkg}/'):])
            if not dep:
                raise SystemExit(f'{group}.bakes: {path} reads {word}, which no earlier row writes')
            deps.append(dep)
        if word == '{zone-weather-areas}':
            inputs.append(WEATHER_TABLE)
    shipped = [] if intermediate else [path]

    def run(ctx, stage):
        target = (ctx.state / 'intermediate' / path) if intermediate else (stage / path)
        target.parent.mkdir(parents=True, exist_ok=True)
        if target.exists():
            target.unlink()
        args = []
        for word in words:
            if word == '{zone-weather-areas}':
                args += weather_areas()
                continue
            if word.startswith('{pkg}/'):
                rel = word[len('{pkg}/'):]
                staged = ctx.state / 'intermediate' / rel
                word = str(staged if staged.exists() else ctx.out / rel)
            args.append(word.replace('{install}', str(ctx.data)).replace('{out}', str(target)))
        env = ctx.env() if env_mode == 'FFXI_DATA_DIR' else {
            k: v for k, v in ctx.env().items() if k != 'FFXI_DATA_DIR'}
        ctx.sh(STEPS[name], [ctx.tool(tool), *args], env=env)
        if not target.is_file():
            raise StepFailed(f'{tool} did not write {path}')

    step(name, group, shipped, run, deps=deps, inputs=inputs + [f'scripts/game-recipe/{group}.bakes'],
         tools=[tool], memory_gb=10 if 'actions' in path else 2,
         intermediates=[path] if intermediate else [],
         soft=f'{group} {path}' if soft else None)
    return name


for table in sorted(RECIPE.glob('*.bakes')):
    group = table.stem
    producers = {}
    for line in recipe_lines(table.name):
        fields = line.split('\t')
        if len(fields) != 4:
            raise SystemExit(f'{table.name}: expected 4 tab-separated columns: {line!r}')
        output, env_mode, tool, arguments = fields
        producers[output.lstrip('?').lstrip('~')] = bake_step(group, output, env_mode, tool, arguments, producers)
