# Equipment material classes

Clean-room behaviour specification, written from a reading of the owned,
unpacked `FFXiMain.dll` (the skinned character mesh drawing routine and the
generic mesh drawing routine) and the owned data. Prose only; no client code
is reproduced. It answers why the Armor 2 wardrobe bake stopped at
"Unsupported original equipment material (power 42, specular 4)".

## The material block

A skinned mesh's drawing list switches materials with opcode `0x8010`,
followed by a 44-byte block (`formats::skinned::Face::material`). The
fields the client reads, by offset into the block:

- **+0..+3**: the material colour bytes (red, green, blue, alpha), scaled by
  the scene's global colour and used as the second texture stage's constant
  colour on the plain path.
- **+13** (low four bits): the display class the occlusion rules test
  (`original_gear::display_type`, already implemented).
- **+14** (16-bit word): the environment switch (see below).
- **+16** (float): the light scale. The client multiplies each active
  light's diffuse colour by it; the character routine also sets the ambient
  term to the scene ambient times this value (each channel capped at 255).
- **+28** (16-bit word): with a per-actor flag set, the character routine
  treats the face as display class 8 (not needed for the wardrobe).
- **+36** (float): the highlight strength.
- **+40** (float): the highlight class, the value the engine has called
  "specular".

## The highlight class is a switch

The client reads the +40 value once per block and compares it with zero.
Nothing else in either routine reads it. So:

- **0**: the plain path. The second stage multiplies the textured, lit
  colour by the material colour (doubled), and the alpha by the stage's
  constant alpha (0x80 on characters) times four, so the texel alpha is
  doubled and then alpha-tested: on plain faces the texel alpha is coverage
  (hair, fringes, lace). The test keeps what is greater than 0x60, so a
  texel alpha of 0x33 is drawn and 0x22 is not.
- **any non-zero value** (the owned data has 1 and 4; 2 and 3 would take the
  same path): the highlight path, when the client's environment-mapping
  option is on (with it off, every block takes the plain path). Classes
  1-4 are therefore not levels or different looks: they all draw the same
  way, and only +36 and the texture differ between materials.

## The highlight path

On the highlight path the second texture stage is set up so that:

- its image is the engine-wide highlight sprite named `cubemap spec` (a
  64x64 block-compressed image in `ROM/0/0.DAT`, inside an `emap` record: a
  soft white radial spot on black, alpha about one half everywhere);
- its texture coordinates are the camera-space reflection vector of each
  vertex, transformed by a matrix that is the identity with the Y and Z axes
  negated, combined with a camera matrix and one more matrix the scene sets
  each frame, so the spot slides over the surface as the actor or camera
  turns;
- the colour is the lit texel colour **plus** the texel's alpha times the
  sprite colour: the texture alpha is the highlight mask (where the
  painted metal shines), not coverage;
- the alpha is the texel alpha **plus** the sprite alpha (about one half),
  so these faces always pass the alpha test: they are drawn solid.

The strength (+36) is halved, truncated to an integer and written into the
stage's constant alpha; the stage operations configured on this path do not
read that constant (observed; its use, if any, is elsewhere).

When the +14 word is non-zero and the scene has an environment image, the
same combination is used with the scene's environment image looked up by
the camera-space normal instead of the highlight sprite (36 owned wardrobe
blocks have this word set).

## Owned data census

`ffxi-probe gear-materials` over every file the wardrobe and gear manifests
pin (3,860 files): 7,642 distinct blocks per mesh; class 0 in
6,684, class 1 in 955, class 4 in three, and no 2 or 3:

- `ROM/315/75.DAT`, mesh `hh_g` (Elvaan female Erilaz hands, Armor 2):
  colour 80 80 80 00, display class 5, light scale 1, strength 42;
- `ROM/35/61.DAT`, mesh `wep0` (Hume female main weapon model 240, a town
  resident's): strength 32;
- `ROM/52/35.DAT`, mesh `hh_2` (Mithra body model 22, a town resident's):
  strength 64, beside class-1 blocks of strength 64 in the same file.

The two resident pieces were the "two materials with specular 4" the
resident wardrobe scope used to skip (`--wardrobe-sources`); the
wardrobe now pins them. Strengths seen with class 1 range from 20 to 128 (100, 50 and 80
most often).

## A second Armor 2 refusal: a normal that is not a number

With the classes admitted, the bake stopped once more: the Galka Azimuth
Hood (`ROM/327/61.DAT`, wardrobe body 8, head model 341) has a
single-influence vertex whose stored normal is not-a-number in all three
components (its position and texture coordinates are ordinary). The client
does not check vertex data; it passes the normal to its fixed-function
lighting, where it carries no direction. The engine now reads a non-finite
normal as the zero vector (each influence's triple cleared as a whole; the
posed mesh normalises it to zero) while positions, weights and texture
coordinates stay strictly checked (`formats::skinned`).

## Engine consequences

- `original_gear::material` reads a block as `Plain` (class 0 or no block)
  or `Highlight { class, strength }` (any other finite class);
  `alpha_cutoff` is 0 (solid) for every highlight class and 49/255 for plain
  blocks (it was 0.25, which cut away faces painted with alpha 0x33, such as
  the shaft of main hand model 438). Non-finite classes or strengths and
  negative strengths stay refused (none occur in the owned data).
- The moving highlight sprite and the environment-image variant are not
  drawn by the engine's unlit character composition; drawing them needs a second, view-dependent texture lookup in the
  character surface shader.
