//! Bounded own inventory with authored rewards and verified real starter scroll IDs.
use crate::journey::Journey;
pub mod drop_items;
pub use drop_items::{crystal, drop_item, DropItem, CLUSTERS, CRYSTALS};
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u32)]
pub enum Item {
    FoeRequiemScroll = 4976,
    FoeRequiemIIScroll = 4977,
    FoeRequiemIIIScroll = 4978,
    FoeRequiemIVScroll = 4979,
    FoeRequiemVScroll = 4980,
    FoeRequiemVIScroll = 4981,
    HordeLullabyScroll = 4984,
    ArmysPaeonScroll = 4986,
    ArmysPaeonIIScroll = 4987,
    ArmysPaeonIIIScroll = 4988,
    ArmysPaeonIVScroll = 4989,
    ArmysPaeonVScroll = 4990,
    MagesBalladScroll = 4994,
    MagesBalladIIScroll = 4995,
    KnightsMinneScroll = 4997,
    KnightsMinneIIScroll = 4998,
    KnightsMinneIIIScroll = 4999,
    KnightsMinneIVScroll = 5000,
    ValorMinuetScroll = 5002,
    ValorMinuetIIScroll = 5003,
    ValorMinuetIIIScroll = 5004,
    ValorMinuetIVScroll = 5005,
    SwordMadrigalScroll = 5007,
    BladeMadrigalScroll = 5008,
    HuntersPreludeScroll = 5009,
    ArchersPreludeScroll = 5010,
    SheepfoeMamboScroll = 5011,
    DragonfoeMamboScroll = 5012,
    FowlAubadeScroll = 5013,
    HerbPastoralScroll = 5014,
    ShiningFantasiaScroll = 5016,
    ScopsOperettaScroll = 5017,
    PuppetsOperettaScroll = 5018,
    GoldCapriccioScroll = 5020,
    WardingRoundScroll = 5022,
    GoblinGavotteScroll = 5023,
    AdvancingMarchScroll = 5027,
    VictoryMarchScroll = 5028,
    BattlefieldElegyScroll = 5029,
    CarnageElegyScroll = 5030,
    SinewyEtudeScroll = 5032,
    DextrousEtudeScroll = 5033,
    VivaciousEtudeScroll = 5034,
    QuickEtudeScroll = 5035,
    LearnedEtudeScroll = 5036,
    SpiritedEtudeScroll = 5037,
    EnchantingEtudeScroll = 5038,
    HerculeanEtudeScroll = 5039,
    UncannyEtudeScroll = 5040,
    VitalEtudeScroll = 5041,
    SwiftEtudeScroll = 5042,
    SageEtudeScroll = 5043,
    LogicalEtudeScroll = 5044,
    BewitchingEtudeScroll = 5045,
    FireCarolScroll = 5046,
    IceCarolScroll = 5047,
    WindCarolScroll = 5048,
    EarthCarolScroll = 5049,
    LightningCarolScroll = 5050,
    WaterCarolScroll = 5051,
    LightCarolScroll = 5052,
    DarkCarolScroll = 5053,
    FireThrenodyScroll = 5062,
    IceThrenodyScroll = 5063,
    WindThrenodyScroll = 5064,
    EarthThrenodyScroll = 5065,
    LtngThrenodyScroll = 5066,
    WaterThrenodyScroll = 5067,
    LightThrenodyScroll = 5068,
    DarkThrenodyScroll = 5069,
    MagicFinaleScroll = 5070,
    FoeLullabyScroll = 5071,
    GoddessHymnusScroll = 5072,
    ChocoboMazurkaScroll = 5073,
    MaidensVirelaiScroll = 5074,
    RaptorMazurkaScroll = 5075,
    Flute = 17345,
    Cornette = 17344,
    Piccolo = 17347,
    Gemshorn = 17351,
    SirenFlute = 17346,
    Traversiere = 17348,
    Horn = 17352,
    AngelsFlute = 17350,
    Crumhorn = 17361,
    Shofar = 17362,
    MapleHarp = 17353,
    Harp = 17354,
    RoseHarp = 17355,
    LamiaHarp = 17356,
    EbonyHarp = 17357,
    MythicHarp = 17359,
    CytharaAnglica = 17364,
    PaperKnife = 16766,
    ChoralRoundlet = 13857,
    ChoralJstcorps = 12647,
    ChoralCuffs = 13970,
    ChoralCannions = 14223,
    ChoralSlippers = 14098,
    BardTestimony = 1435,
    NinjaTestimony = 1438,
    BlueMageTestimony = 2331,
    CorsairTestimony = 2332,
    DancerTestimony = 2556,
    ScholarTestimony = 2557,
    ImmortalsScimitar = 17717,
    MagusKeffiyeh = 15265,
    MagusJubbah = 14521,
    MagusBazubands = 14928,
    MagusShalwar = 15600,
    MagusCharuqs = 15684,
    Yoshimitsu = 18311,
    TrumpGun = 18702,
    CorsairsTricorne = 15266,
    CorsairsFrac = 14522,
    CorsairsGants = 14929,
    CorsairsCulottes = 15601,
    CorsairsBottes = 15685,
    WarHoop = 19203,
    DancersTiara = 16138,
    DancersCasaque = 14578,
    DancersBangles = 15002,
    DancersTights = 15659,
    DancersToeShoes = 15746,
    ScholarsMortarboard = 16140,
    ScholarsGown = 14580,
    ScholarsBracers = 15004,
    ScholarsPants = 16311,
    ScholarsLoafers = 15748,
    NinjaHatsuburi = 13869,
    NinjaChainmail = 13782,
    NinjaTekko = 13973,
    NinjaHakama = 14226,
    NinjaKyahan = 14101,
    InfernoClaws = 18754,
    Animator = 17859,
    TurboAnimator = 17858,
    AnimatorPlusOne = 17857,
    AutomatonOil = 18731,
    AutomatonOilPlusOne = 18732,
    AutomatonOilPlusTwo = 18733,
    PuppetmasterTestimony = 2333,
    PuppetryTaj = 40159,
    PuppetryTobe = 40160,
    PuppetryDastanas = 40161,
    PuppetryChuridars = 40162,
    PuppetryBabouches = 40163,
    Strobe = 2238,
    TensionSpring = 2239,
    Inhibitor = 2240,
    TensionSpringII = 2241,
    ManaBooster = 2242,
    Loudspeaker = 2243,
    Scanner = 2244,
    LoudspeakerII = 2245,
    Accelerator = 2246,
    Scope = 2247,
    PatternReader = 2248,
    AcceleratorII = 2249,
    ShockAbsorber = 2250,
    ArmorPlate = 2251,
    Analyzer = 2252,
    ArmorPlateII = 2253,
    Stabilizer = 2254,
    VoltGun = 2255,
    HeatSeeker = 2256,
    StabilizerII = 2257,
    ManaJammer = 2258,
    Heatsink = 2259,
    StealthScreen = 2260,
    ManaJammerII = 2261,
    AutoRepairKit = 2262,
    Flashbulb = 2263,
    DamageGauge = 2264,
    AutoRepairKitII = 2265,
    ManaTank = 2266,
    ManaConverter = 2267,
    ManaConserver = 2268,
    ManaTankII = 2269,
    Attuner = 2322,
    TacticalProcessor = 2323,
    DrumMagazine = 2324,
    Equalizer = 2325,
    TargetMarker = 2326,
    ManaChanneler = 2327,
    Eraser = 2328,
    SmokeScreen = 2329,
    ReactiveShield = 2347,
    Tranquilizer = 2348,
    TurboCharger = 2349,
    Schurzen = 2350,
    Dynamo = 2351,
    Condenser = 2352,
    OpticFiber = 2353,
    Economizer = 2354,
    FlameHolder = 2409,
    IceMaker = 2410,
    Replicator = 2411,
    Hammermill = 2412,
    Coiler = 2413,
    SteamJacket = 2414,

    KukulcanStaff = 40153,
    EvokersHorn = 40154,
    EvokersDoublet = 40155,
    EvokersBracers = 40156,
    EvokersSpats = 40157,
    EvokersPigaches = 40158,
    SummonerTestimony = 1440,
    CarbuncleRuby = 1125,
    FireSpiritPact = 4896,
    IceSpiritPact = 4897,
    AirSpiritPact = 4898,
    EarthSpiritPact = 4899,
    ThunderSpiritPact = 4900,
    WaterSpiritPact = 4901,
    LightSpiritPact = 4902,
    DarkSpiritPact = 4903,

    Peregrine = 40147,
    DrachenArmet = 40148,
    DrachenMail = 40149,
    DrachenGloves = 40150,
    DrachenBrais = 40151,
    DrachenGreaves = 40152,
    DragoonTestimony = 1439,
    Angon = 18259,
    BarbaroiAxe = 40141,
    BeastHelm = 40142,
    BeastJackcoat = 40143,
    BeastGloves = 40144,
    BeastTrousers = 40145,
    BeastGaiters = 40146,
    BeastmasterTestimony = 1434,
    CarrotBroth = 17860,
    FamousCarrotBroth = 17861,
    HerbalBroth = 17864,
    SingingHerbalBroth = 17865,
    FishBroth = 17876,
    FishOilBroth = 17877,
    PetFoodAlpha = 17016,
    PetFoodBeta = 17017,
    PetFoodGamma = 17018,
    PetFoodDelta = 17019,
    PetFoodEpsilon = 17020,
    PetFoodZeta = 17021,
    PetRoborant = 19251,
    PetPoultice = 19252,

    BarfireScroll = 4668,
    BarblizzardScroll = 4669,
    BaraeroScroll = 4670,
    BarstoneScroll = 4671,
    BarthunderScroll = 4672,
    BarwaterScroll = 4673,
    BarfiraScroll = 4674,
    BarblizzaraScroll = 4675,
    BaraeraScroll = 4676,
    BarstonraScroll = 4677,
    BarthundraScroll = 4678,
    BarwateraScroll = 4679,
    BarsleepScroll = 4680,
    BarpoisonScroll = 4681,
    BarparalyzeScroll = 4682,
    BarblindScroll = 4683,
    BarsilenceScroll = 4684,
    BarpetrifyScroll = 4685,
    BarvirusScroll = 4686,
    RecallJugnerScroll = 4687,
    RecallPashhScroll = 4688,
    RecallMeriphScroll = 4689,
    BarsleepraScroll = 4694,
    BarpoisonraScroll = 4695,
    BarparalyzraScroll = 4696,
    BarblindraScroll = 4697,
    BarsilenceraScroll = 4698,
    BarpetraScroll = 4699,
    BarviraScroll = 4700,
    AuspiceScroll = 4704,
    PhalanxScroll = 4714,
    PhalanxIIScroll = 6571,
    TeleportYhoatScroll = 4728,
    TeleportAltepScroll = 4729,
    TeleportHollaScroll = 4730,
    TeleportDemScroll = 4731,
    TeleportMeaScroll = 4732,
    ProtectraScroll = 4733,
    ProtectraIIScroll = 4734,
    ProtectraIIIScroll = 4735,
    ProtectraIVScroll = 4736,
    ProtectraVScroll = 4737,
    ShellraScroll = 4738,
    ShellraIIScroll = 4739,
    ShellraIIIScroll = 4740,
    ShellraIVScroll = 4741,
    ShellraVScroll = 4742,
    ReraiseScroll = 4743,
    InvisibleScroll = 4744,
    SneakScroll = 4745,
    DeodorizeScroll = 4746,
    TeleportVahzlScroll = 4747,
    RaiseIIIScroll = 4748,
    ReraiseIIScroll = 4749,
    ReraiseIIIScroll = 4750,
    FlareScroll = 4812,
    FlareIIScroll = 4813,
    FreezeScroll = 4814,
    FreezeIIScroll = 4815,
    TornadoScroll = 4816,
    TornadoIIScroll = 4817,
    QuakeScroll = 4818,
    QuakeIIScroll = 4819,
    BurstScroll = 4820,
    BurstIIScroll = 4821,
    FloodScroll = 4822,
    FloodIIScroll = 4823,
    BioIIIScroll = 4840,
    BurnScroll = 4843,
    FrostScroll = 4844,
    ChokeScroll = 4845,
    RaspScroll = 4846,
    ShockScroll = 4847,
    DrownScroll = 4848,
    RetraceScroll = 4873,
    BlazeSpikesScroll = 4857,
    IceSpikesScroll = 4858,
    ShockSpikesScroll = 4859,
    WarpScroll = 4869,
    WarpIIScroll = 4870,
    EscapeScroll = 4871,
    TractorScroll = 4872,
    BlindIIScroll = 4884,

    Shortbow = 17152,
    WrappedBow = 17154,
    RapidBow = 17157,
    Longbow = 17160,
    GreatBow = 17162,
    WarBow = 17164,
    LightCrossbow = 17216,
    Zamburak = 17218,
    HeavyCrossbow = 17220,
    BanditsGun = 17257,
    DeluxeCarbine = 17274,
    CoarseBoomerang = 17290,
    Boomerang = 17280,
    CombatCastersBoomerang = 17282,
    RisingSun = 17286,
    StoneArrow = 17330,
    IronArrow = 17320,
    SilverArrow = 17321,
    BronzeBolt = 17339,
    MythrilBolt = 17337,
    DarksteelBolt = 17338,
    Bullet = 17340,
    IronBullet = 17312,
    Pebble = 17296,
    Tathlum = 17298,
    Astragalos = 17299,
    Dart = 17307,
    Hyo = 17310,
    DartPlus1 = 17311,

    MapleShield = 12290,
    ElmShield = 12291,
    MahoganyShield = 12292,
    OakShield = 12293,
    LeatherShield = 12294,
    Aspis = 12299,
    Targe = 12300,
    Buckler = 12301,
    Hoplon = 12311,

    Claymore = 16583,
    TwoHandedSword = 16589,
    MythrilClaymore = 16584,
    Greatsword = 16590,
    DarksteelClaymore = 16585,
    Zweihander = 16591,
    BronzeAxe = 16640,
    Battleaxe = 16643,
    WarPick = 16650,
    MythrilAxe = 16644,
    DarksteelAxe = 16645,
    DarksteelPick = 16652,
    ButterflyAxe = 16704,
    Greataxe = 16705,
    HeavyAxe = 16706,
    Kheten = 18207,
    HeavyDarksteelAxe = 16724,
    BerserkersAxe = 16729,
    BronzeZaghnal = 16768,
    BrassZaghnal = 16769,
    Zaghnal = 16770,
    MythrilZaghnal = 16796,
    MandibularSickle = 18050,
    Harpoon = 16832,
    BronzeSpear = 16833,
    BrassSpear = 16834,
    Spear = 16835,
    Halberd = 16836,
    Partisan = 16839,
    GoldenSpear = 16842,

    BrassCap = 12449,
    BrassHarness = 12577,
    BrassMittens = 12705,
    BrassSubligar = 12833,
    BrassLeggings = 12961,
    PoetsCirclet = 12473,
    LinenRobe = 12601,
    LinenCuffs = 12729,
    LinenSlops = 12857,
    HollyClogs = 12985,
    BeetleMask = 12455,
    BeetleHarness = 12583,
    BeetleMittens = 12711,
    BeetleSubligar = 12835,
    BeetleLeggings = 12967,
    WoolHat = 12474,
    WoolRobe = 12602,
    WoolCuffs = 12730,
    WoolSlops = 12858,
    ChestnutSabots = 12986,
    PaddedCap = 12450,
    PaddedArmor = 12578,
    IronMittens = 12706,
    IronSubligar = 12836,
    Leggings = 12962,
    StuddedBandana = 12442,
    StuddedVest = 12570,
    StuddedGloves = 12698,
    StuddedTrousers = 12826,
    StuddedBoots = 12954,
    MythrilSallet = 12417,
    MythrilBreastplate = 12545,
    MythrilGauntlets = 12673,
    MythrilCuisses = 12801,
    MythrilLeggings = 12929,
    WoolCap = 12467,
    WoolGambison = 12595,
    WoolBracers = 12723,
    WoolHose = 12851,
    WoolSocks = 12979,
    SilkHat = 12476,
    SilkCoat = 12604,
    SilkCuffs = 12732,
    SilkSlops = 12860,
    Pigaches = 12988,
    Bascinet = 12427,
    BattleJupon = 12596,
    BattleHose = 12852,
    PlatinumBangles = 13985,
    ClownsSubligar = 14288,
    StyrneByrnie = 11344,
    VelaJustaucorps = 11346,

    BrassBaghnakhs = 16407,
    MythrilClaws = 16412,
    Patas = 16419,
    BonePatas = 16420,
    Tigerfangs = 16422,
    Dagger = 16450,
    DarksteelKnife = 16468,
    CermetKnife = 16469,
    HoplitesHarpe = 18006,
    BrassXiphos = 16531,
    MythrilSword = 16537,
    KnightsSword = 16567,
    CermetSword = 16539,
    GoldSword = 16569,
    BoneCudgel = 17026,
    OakCudgel = 17027,
    DarksteelMace = 17037,
    HollyPole = 17096,
    MahoganyPole = 17099,
    EbonyPole = 17100,

    AsceticsRing = 13440,
    HermitsRing = 13475,
    SaintlyRing = 13282,
    CunningEarring = 14760,
    SmilodonRing = 15836,
    HarvestEarring = 14804,
    HeimsEarring = 14805,
    KshamaRingFour = 14683,
    FlameRing = 14630,
    AquaRing = 14632,
    SoilRing = 14634,
    BreezeRing = 14636,
    ThunderRing = 14638,
    SnowRing = 14640,
    StoneskinScroll = 4662,
    EsunaScroll = 4703,
    SacrificeScroll = 4702,
    /// Provisional community-roster item ID; this identity is not owned-client certified.
    EraseScroll = 4751,
    BanishgaScroll = 4646,
    BanishgaIIScroll = 4647,
    ReposeScroll = 4721,
    CuraScroll = 4701,
    HolyScroll = 4629,
    HasteScroll = 4665,
    BlinkScroll = 4661,
    AquaveilScroll = 4663,
    StunScroll = 4860,
    FlashScroll = 4720,
    EnfireScroll = 4708,
    EnblizzardScroll = 4709,
    EnaeroScroll = 4710,
    EnstoneScroll = 4711,
    EnthunderScroll = 4712,
    EnwaterScroll = 4713,
    EnfireIIScroll = 4722,
    EnblizzardIIScroll = 4723,
    EnaeroIIScroll = 4724,
    EnstoneIIScroll = 4725,
    EnthunderIIScroll = 4726,
    EnwaterIIScroll = 4727,
    BanishScroll = 4636,
    BanishIIScroll = 4637,
    BanishIIIScroll = 4638,
    PoisonaScroll = 4622,
    BlindnaScroll = 4624,
    ParalynaScroll = 4623,
    SilenaScroll = 4625,
    StonaScroll = 4626,
    VirunaScroll = 4627,
    CursnaScroll = 4628,
    SanDorianFlag = 181,
    /// Treasures of Aht Urhgan finale rewards (28I): owned general item 129
    /// and owned armor rows 15807-15809 and 16070 (`bake_toau_finale` checks
    /// each id and English name against the owned item tables). Identity
    /// only: no equipment stats or furnishing effects are claimed.
    ImperialStandard = 129,
    BalrahnsRing = 15807,
    UlthalamsRing = 15808,
    JalzahnsRing = 15809,
    GloryCrown = 16070,
    PrelateKey = 1137,
    GhelsbaChestKey = 1024,
    PalboroughChestKey = 1025,
    GiddeusChestKey = 1026,
    WarriorTestimony = 1426,
    MonkTestimony = 1427,
    WhiteMageTestimony = 1428,
    BlackMageTestimony = 1429,
    RedMageTestimony = 1430,
    ThiefTestimony = 1431,
    PaladinTestimony = 1432,
    ReprisalScroll = 4715,
    RangerTestimony = 1436,
    SamuraiTestimony = 1437,
    Magoroku = 40122,
    MyochinKabuto = 40123,
    MyochinDomaru = 40124,
    MyochinKote = 40125,
    MyochinHaidate = 40126,
    MyochinSuneAte = 40127,
    SnipingBow = 40116,
    HuntersBeret = 40117,
    HuntersJerkin = 40118,
    HuntersBracers = 40119,
    HuntersBraccae = 40120,
    HuntersSocks = 40121,

    DarkKnightTestimony = 1433,
    RavenScythe = 40110,
    ChaosBurgeonet = 40111,
    ChaosCuirass = 40112,
    ChaosGauntlets = 40113,
    ChaosFlanchard = 40114,
    ChaosSollerets = 40115,
    AbsorbStrScroll = 40130,
    AbsorbDexScroll = 40131,
    AbsorbVitScroll = 40132,
    AbsorbAgiScroll = 40133,
    AbsorbIntScroll = 40134,
    AbsorbMndScroll = 40135,
    AbsorbChrScroll = 40136,
    AbsorbTpScroll = 40137,
    AbsorbAccuracyScroll = 40138,
    DrainIIScroll = 40139,
    DreadSpikesScroll = 40140,

    InstantWarp = 4181,
    TonkoIchiScroll = 4961,
    UtsusemiIchiScroll = 4946,
    KatonIchiScroll = 4928,
    HyotonIchiScroll = 4931,
    HutonIchiScroll = 4934,
    DotonIchiScroll = 4937,
    RaitonIchiScroll = 4940,
    SuitonIchiScroll = 4943,
    KurayamiIchiScroll = 4955,
    HojoIchiScroll = 4952,
    MonomiIchiScroll = 4964,
    DokumoriIchiScroll = 4958,
    JubakuIchiScroll = 4949,
    TonkoNiScroll = 4962,
    UtsusemiNiScroll = 4947,
    KatonNiScroll = 4929,
    HyotonNiScroll = 4932,
    HutonNiScroll = 4935,
    DotonNiScroll = 4938,
    RaitonNiScroll = 4941,
    SuitonNiScroll = 4944,
    KurayamiNiScroll = 4956,
    HojoNiScroll = 4953,
    KatonSanScroll = 4930,
    HyotonSanScroll = 4933,
    HutonSanScroll = 4936,
    DotonSanScroll = 4939,
    RaitonSanScroll = 4942,
    SuitonSanScroll = 4945,
    Uchitake = 1161,
    Tsurara = 1164,
    KawahoriOgi = 1167,
    Makibishi = 1170,
    Hiraishin = 1173,
    MizuDeppo = 1176,
    Shihei = 1179,
    Jusatsu = 1182,
    Kaginawa = 1185,
    SairuiRan = 1188,
    Kodoku = 1191,
    ShinobiTabi = 1194,
    SanjakuTenugui = 2553,
    FireCard = 2176,
    IceCard = 2177,
    WindCard = 2178,
    EarthCard = 2179,
    ThunderCard = 2180,
    WaterCard = 2181,
    LightCard = 2182,
    DarkCard = 2183,
    EchoDrops = 4151,
    Antidote = 4148,
    EyeDrops = 4150,
    HolyWater = 4154,
    DiaScroll = 4631,
    DiaIIScroll = 4632,
    DiaIIIScroll = 4633,
    SlowIIScroll = 6569,
    ParalyzeIIScroll = 6570,
    DiagaScroll = 4641,
    SlowScroll = 4664,
    ParalyzeScroll = 4666,
    SilenceScroll = 4667,
    GravityScroll = 4824,
    PoisonScroll = 4828,
    PoisonIIScroll = 4829,
    BioScroll = 4838,
    BioIIScroll = 4839,
    DrainScroll = 4853,
    AspirScroll = 4855,
    SleepScroll = 4861,
    BlindScroll = 4862,
    BindScroll = 4866,
    SleepIIScroll = 4867,
    DispelScroll = 4868,
    SleepgaScroll = 4881,
    SleepgaIIScroll = 4882,
    PoisongaScroll = 4833,

    ProtectScroll = 4651,
    ProtectIIScroll = 4652,
    ProtectIIIScroll = 4653,
    ProtectIVScroll = 4654,
    ShellScroll = 4656,
    ShellIIScroll = 4657,
    ShellIIIScroll = 4658,
    ShellIVScroll = 4659,
    RegenScroll = 4716,
    RegenIIScroll = 4718,
    RegenIIIScroll = 4719,
    RefreshScroll = 4717,

    CuragaScroll = 4615,
    CuragaIIScroll = 4616,
    CuragaIIIScroll = 4617,
    CuragaIVScroll = 4618,
    RaiseScroll = 4620,
    RaiseIIScroll = 4621,
    LauanShield = 12289,
    BronzeCap = 12448,
    BronzeHarness = 12576,
    BronzeMittens = 12704,
    BronzeSubligar = 12832,
    BronzeLeggings = 12960,
    Circlet = 12472,
    Robe = 12600,
    Cuffs = 12728,
    Slops = 12856,
    AshClogs = 12984,
    LeatherBandana = 12440,
    LeatherVest = 12568,
    LeatherGloves = 12696,
    LeatherTrousers = 12824,
    LeatherHighboots = 12952,
    LeatherGorget = 13081,
    FeatherCollar = 13075,
    LeatherBelt = 13192,
    HekoObi = 13204,
    Cape = 13583,
    RabbitMantle = 13594,
    KindredSeal = 1127,
    /// Beastmen's Seal (LandSandBoat item 1126): a field monster's seal
    /// (`crate::seals`), Shami's currency for the orbs (`crate::bcnm`).
    BeastmensSeal = 1126,
    /// The five orbs of the orb battlefields (`crate::bcnm`; LandSandBoat
    /// item ids). No source supplies them yet.
    CloudyOrb = 1551,
    SkyOrb = 1552,
    StarOrb = 1131,
    CometOrb = 1177,
    MoonOrb = 1130,
    /// re791: the Nomad Moogle's limit-break crests (LandSandBoat item ids).
    KindredsCrest = 2955,
    HighKindredsCrest = 2956,
    AncientPapyrus = 1088,
    ExorayMold = 1089,
    BombCoal = 1090,
    BlackTigerFang = 884,
    TigerHide = 861,
    DelkfuttKey = 549,
    CoeurlMeat = 4377,
    QuadavCharm = 495,
    QuadavAuguryShell = 494,
    TenshodoInvite = 548,
    YagudoFeather = 841,
    RockSalt = 936,
    MetalKnuckles = 16392,
    Katars = 16399,
    MythrilDagger = 16451,
    MythrilKnife = 16467,
    MythrilDegen = 16518,
    Longsword = 16566,
    ChestnutClub = 17025,
    MythrilRod = 17061,
    ElmStaff = 17090,
    OakPole = 17098,

    CrystalBass = 4528,
    MineGravel = 597,
    MythrilSand = 599,
    Pickaxe = 605,
    ParanaShield = 12298,
    DamselflyWorm = 537,
    MagickedSkull = 538,
    CrabApron = 539,
    TrailToken = 1,
    TrainingSalve = 2,
    TrainingBlade = 3,
    HealingPrimer = 4,
    ElementalPrimer = 5,
    RabbitHide = 856,
    BombAsh = 928,
    BatFang = 891,
    BatWing = 922,
    BirdFeather = 847,
    Sleepshroom = 4374,
    InsectWing = 846,
    LizardSkin = 852,
    LizardTail = 926,
    AnimalGlue = 937,
    OrcishAxe = 16656,
    OrcishMailScales = 1112,
    Cesti = 16385,
    BronzeKnife = 16465,
    OnionDagger = 16482,
    OnionKnife = 16483,
    // re9xx: the quest items the engine had no row for. LandSandBoat's item_basic
    // sells these on the Auction House (a category, a BaseSell, no EX or RARE
    // flag), so the engine's own auction rule stocks them; a carried quest's
    // trade takes them from the bag.
    Marguerite = 958,
    ShakudoIngot = 1738,
    SquareOfBallonCloth = 1739,
    Iolite = 1740,
    HighQualityEftSkin = 1741,
    Rolanberry881 = 4529,
    Rolanberry874 = 4530,
    Rolanberry864 = 4531,
    // re9xx: the quest items of the trades the second supply slice opens.
    EngravedKey = 535,
    MoblinHotrok = 1729,
    SteamClock = 550,
    SilkwormEgg = 4526,
    LumberingHorn = 910,
    RampagingHorn = 911,
    PileOfAnswerSheets = 544,
    ScorpionStinger = 1017,
    StarmiteShell = 906,
    MagickedSteel = 1696,
    SpruceLumber = 1697,
    ExtraFineFile = 1698,
    TenOfCups = 969,
    SandCharm = 13095,
    ClusterCore = 1667,
    DemonPen = 1653,
    PinchOfHoaryBombAsh = 1669,
    Tremorstone = 2796,
    BrokenLuShangsFishingRod = 489,
    DishOfGusgenClay = 569,
    // The serpent generals' quest items (Fist of the People, When the Bow
    // Breaks, Soothing Waters, Embers of His Past).
    RustyMedal = 2461,
    FrayedArrow = 2462,
    TuftOfColorfulHair = 2463,
    Hydrangea = 2729,
    // Fistful of Fury.
    MorbolgerVine = 1013,
    OnionSword = 16534,
    BronzeSword = 16535,
    OnionRod = 17068,
    OnionStaff = 17104,
    AshStaff = 17088,
    CureIIScroll = 4610,
    CureIIIScroll = 4611,
    CureIVScroll = 4612,
    CureVScroll = 4613,
    FireScroll = 4752,
    FireIIScroll = 4753,
    FireIIIScroll = 4754,
    FireIVScroll = 4755,
    BlizzardScroll = 4757,
    BlizzardIIScroll = 4758,
    BlizzardIIIScroll = 4759,
    BlizzardIVScroll = 4760,
    AeroScroll = 4762,
    AeroIIScroll = 4763,
    AeroIIIScroll = 4764,
    AeroIVScroll = 4765,
    StoneIIScroll = 4768,
    StoneIIIScroll = 4769,
    StoneIVScroll = 4770,
    ThunderScroll = 4772,
    ThunderIIScroll = 4773,
    ThunderIIIScroll = 4774,
    ThunderIVScroll = 4775,
    WaterScroll = 4777,
    WaterIIScroll = 4778,
    WaterIIIScroll = 4779,
    WaterIVScroll = 4780,
    CureScroll = crate::spellbook::Scroll::Cure as u32,
    StoneScroll = crate::spellbook::Scroll::Stone as u32,

    // Own artifact-chain block. `crate::artifact_chains` reserves 40000..40036 for
    // its authored placeholders; these are not retail item IDs or retail names.
    FightersAxe = 40000,
    FightersMask = 40001,
    FightersLorica = 40002,
    FightersMufflers = 40003,
    FightersCuisses = 40004,
    FightersCalligae = 40005,
    TempleCesti = 40006,
    TempleCrown = 40007,
    TempleCyclas = 40008,
    TempleGloves = 40009,
    TempleHose = 40010,
    TempleGaiters = 40011,
    HealersHammer = 40012,
    HealersCap = 40013,
    HealersBriault = 40014,
    HealersMitts = 40015,
    HealersTights = 40016,
    HealersDuckbills = 40017,
    WizardsWand = 40018,
    WizardsPetasos = 40019,
    WizardsCoat = 40020,
    WizardsGloves = 40021,
    WizardsTonban = 40022,
    WizardsSabots = 40023,
    WarlocksSword = 40024,
    WarlocksChapeau = 40025,
    WarlocksTabard = 40026,
    WarlocksGloves = 40027,
    WarlocksTights = 40028,
    WarlocksBoots = 40029,
    RoguesKnife = 40030,
    RoguesBonnet = 40031,
    RoguesVest = 40032,
    RoguesArmlets = 40033,
    RoguesCulottes = 40034,
    RoguesPoulaines = 40035,

    // Own effect/ranged modifier block. `crate::equipment_mods` reserves
    // 40036..40042 for its authored placeholders; these are not retail item IDs
    // or retail names.
    AuthoredHasteGear = 40036,
    AuthoredRefreshGear = 40037,
    AuthoredRegainGear = 40038,
    AuthoredEnmityGear = 40039,
    AuthoredRangedAmmo = 40040,
    AuthoredRangedWeapon = 40041,
    GallantSword = 40042,
    GallantCoronet = 40043,
    GallantSurcoat = 40044,
    GallantGauntlets = 40045,
    GallantBreeches = 40046,
    GallantLeggings = 40047,
    FieldNeck20 = 40048,
    FieldNeck40 = 40049,
    FieldNeck60 = 40050,
    FieldNeck75 = 40051,
    FieldMantle20 = 40052,
    FieldMantle40 = 40053,
    FieldMantle60 = 40054,
    FieldMantle75 = 40055,
    FieldBelt20 = 40056,
    FieldBelt40 = 40057,
    FieldBelt60 = 40058,
    FieldBelt75 = 40059,
    FieldEarring1 = 40060,
    FieldEarring25 = 40061,
    FieldEarring50 = 40062,
    FieldEarring75 = 40063,
    FieldRing25 = 40064,
    FieldRing50 = 40065,
    FieldCap65 = 40066,
    FieldCoat65 = 40067,
    FieldGloves65 = 40068,
    FieldTrousers65 = 40069,
    FieldBoots65 = 40070,
    FieldCap75 = 40071,
    FieldCoat75 = 40072,
    FieldGloves75 = 40073,
    FieldTrousers75 = 40074,
    FieldBoots75 = 40075,
    TerminalCesti = 40076,
    TerminalDagger = 40077,
    TerminalSword = 40078,
    TerminalGreatsword = 40079,
    TerminalAxe = 40080,
    TerminalGreatAxe = 40081,
    TerminalScythe = 40082,
    TerminalPolearm = 40083,
    TerminalClub = 40084,
    TerminalStaff = 40085,
    TerminalBow = 40086,
    TerminalCrossbow = 40087,
    TerminalGun = 40088,
    TerminalReturning = 40089,
    TerminalThrown = 40090,
    TerminalArrow = 40091,
    TerminalBolt = 40092,
    TerminalBullet = 40093,
    TerminalShield = 40094,
    InitiateKatana = 40100,
    ScoutKatana = 40101,
    AdeptKatana = 40102,
    VeteranKatana = 40103,
    MasterKatana = 40104,
    InitiateGreatKatana = 40105,
    ScoutGreatKatana = 40106,
    AdeptGreatKatana = 40107,
    VeteranGreatKatana = 40108,
    MasterGreatKatana = 40109,

    FiragaScroll = 4782,
    FiragaIIScroll = 4783,
    FiragaIIIScroll = 4784,
    BlizzagaScroll = 4787,
    BlizzagaIIScroll = 4788,
    BlizzagaIIIScroll = 4789,
    AerogaScroll = 4792,
    AerogaIIScroll = 4793,
    AerogaIIIScroll = 4794,
    StonegaScroll = 4797,
    StonegaIIScroll = 4798,
    StonegaIIIScroll = 4799,
    ThundagaScroll = 4802,
    ThundagaIIScroll = 4803,
    ThundagaIIIScroll = 4804,
    WatergaScroll = 4807,
    WatergaIIScroll = 4808,
    WatergaIIIScroll = 4809,
    // re801: the expansion spells' scrolls and the GEO/RUN gear.
    ShellVScroll = 4660,
    BaramnesiaScroll = 4690,
    BaramnesraScroll = 4691,
    PoisongaIIScroll = 4834,
    AspirIIScroll = 4856,
    CrusadeScroll = 5103,
    RegenIVScroll = 5085,
    FiraScroll = 4916,
    FiraIIScroll = 4917,
    BlizzaraScroll = 4918,
    BlizzaraIIScroll = 4919,
    AeraScroll = 4920,
    AeraIIScroll = 4921,
    StoneraScroll = 4922,
    StoneraIIScroll = 4923,
    ThundaraScroll = 4924,
    ThundaraIIScroll = 4925,
    WateraScroll = 4926,
    WateraIIScroll = 4927,
    CureVIScroll = 4614,
    CuragaVScroll = 4619,
    HolyIIScroll = 4630,
    ProtectVScroll = 4655,
    FireVScroll = 4756,
    BlizzardVScroll = 4761,
    AeroVScroll = 4766,
    StoneVScroll = 4771,
    ThunderVScroll = 4776,
    WaterVScroll = 4781,
    RefreshIIScroll = 4850,
    CuraIIScroll = 5082,
    CuraIIIScroll = 5083,
    FirajaScroll = 4890,
    BlizzajaScroll = 4891,
    AerojaScroll = 4892,
    StonejaScroll = 4893,
    ThundajaScroll = 4894,
    WaterjaScroll = 4895,
    RegenVScroll = 5086,
    GeomancyGalero = 27786,
    GeomancyTunic = 27926,
    GeomancyMitaines = 28066,
    GeomancyPants = 28206,
    GeomancySandals = 28346,
    RuneistBandeau = 27787,
    RuneistCoat = 27927,
    RuneistMitons = 28067,
    RuneistTrousers = 28207,
    RuneistBottes = 28347,
    BaguaGalero = 26664,
    BaguaTunic = 26840,
    BaguaMitaines = 27016,
    BaguaPants = 27192,
    BaguaSandals = 27368,
    FutharkBandeau = 26666,
    FutharkCoat = 26842,
    FutharkMitons = 27018,
    FutharkTrousers = 27194,
    FutharkBoots = 27370,
    AzimuthHood = 26780,
    AzimuthCoat = 26938,
    AzimuthGloves = 27092,
    AzimuthTights = 27277,
    AzimuthGaiters = 27451,
    ErilazGalea = 26782,
    ErilazSurcoat = 26940,
    ErilazGauntlets = 27094,
    ErilazLegGuards = 27279,
    ErilazGreaves = 27453,
    MatreBell = 21460,
    FiliaeBell = 21461,
    EminentBell = 21462,
    NepoteBell = 21463,
    Dunna = 21372,
    /// re816: Children of the Rune's reward (retail item id).
    SowiloClaymore = 20781,
    /// re806: Gifts of the Griffon's plumes (Rholont hands over seven) and
    /// Better Part of Valor's traded Gnole Claw (retail item ids).
    PlumeDor = 2528,
    GnoleClaw = 2521,
    /// re807: Gifts of the Griffon's and Claws of the Griffon's rewards
    /// (retail item ids).
    Deathstone = 812,
    Angelstone = 813,
    /// re846: story rewards v117/v118 do not know (retail item ids,
    /// LandSandBoat's `item_basic`). They are held in the bag in play but
    /// never written into a save or journal: [`Item::kept_beside`].
    Elixir = 4145,
    FullmetalBullet = 19214,
    AdamanIngot = 655,
    JeunoanFlag = 184,
    /// re870: WotG mission 21's rewards (LandSandBoat's `itemRewards`) and
    /// mission 29's Lilac (`item_basic` ids, stacks of 12), kept beside the
    /// save as re846's.
    MolybdenumIngot = 1711,
    OrichalcumIngot = 747,
    AngelSkinOrb = 2744,
    SquareOfFoulard = 2705,
    OxbloodOrb = 2743,
    Lilac = 956,
    /// re870: Songbirds in a Snowstorm's Goliath Worm and reward, Blood of
    /// Heroes' reward (LandSandBoat's `item_basic` stacks 12, 12, 1).
    GoliathWorm = 17010,
    IcarusWing = 4213,
    RamStaff = 18612,
    /// The Assault point shops' armour and accessories (`crate::assault`,
    /// `kept_gear`; LandSandBoat's `item_basic` ids), kept beside the save
    /// as re846's.
    StoicEarring = 15970,
    UnfetteredRing = 15775,
    TemperedChain = 15521,
    PotentBelt = 15884,
    MiraculousCape = 15490,
    AmirKolluks = 14933,
    PahluwanQalansuwa = 16069,
    YigitSeraweels = 15606,
    AntivenomEarring = 15971,
    EbullientRing = 15776,
    EnlightenedChain = 15522,
    SpectralBelt = 15885,
    BullseyeCape = 15491,
    YigitGages = 14935,
    AmirBoots = 15688,
    PahluwanSeraweels = 15609,
    InsomniaEarring = 15972,
    HaleRing = 15777,
    ChivalrousChain = 15523,
    PreciseBelt = 15886,
    IntensifyingCape = 15492,
    PahluwanDastanas = 14940,
    YigitCrackows = 15690,
    AmirKorazin = 14525,
    VisionEarring = 15973,
    UnyieldingRing = 15778,
    FortifiedChain = 15524,
    ResoluteBelt = 15887,
    BushidoCape = 15493,
    AmirPuggaree = 16062,
    PahluwanCrackows = 15695,
    YigitGomlek = 14527,
    VelocityEarring = 15974,
    GarrulousRing = 15779,
    GrandioseChain = 15525,
    HurlingBelt = 15888,
    InvigoratingCape = 15494,
    YigitTurban = 16064,
    AmirDirs = 15604,
    PahluwanKhazagand = 14530,
    /// The conquest guards' armour and weapons (`crate::conquest`, `kept_gear`;
    /// LandSandBoat's `item_basic` ids), kept beside the save.
    RoyalArchersLongbow = 17167,
    RoyalArchersSword = 16544,
    RoyalFootmansBandana = 12510,
    RoyalFootmansGloves = 12753,
    RoyalFootmansBoots = 13004,
    RoyalArchersCesti = 16691,
    RoyalFootmansTunic = 13718,
    RoyalSpearmansSpear = 16852,
    RoyalFootmansVest = 12630,
    RoyalFootmansTrousers = 12882,
    RoyalSpearmansHorn = 17367,
    RoyalFootmansClogs = 13045,
    RoyalSquiresHalberd = 16844,
    RoyalSquiresHelm = 12431,
    RoyalSquiresMufflers = 12687,
    RoyalSquiresSollerets = 12943,
    RoyalSquiresDagger = 16744,
    RoyalSquiresMace = 17150,
    RoyalSwordsmansBlade = 16601,
    RoyalSquiresChainmail = 12559,
    RoyalSquiresBreeches = 12815,
    RoyalSquiresRobe = 13719,
    RoyalKnightArmyLance = 16851,
    TempleKnightArmySword = 16571,
    RoyalKnightsMufflers = 12686,
    RoyalKnightsSollerets = 12942,
    RoyalKnightsBelt = 13220,
    RoyalKnightsCloak = 13720,
    LegionnairesKnuckles = 16433,
    LegionnairesCrossbow = 17223,
    LegionnairesAxe = 16648,
    LegionnairesCap = 12509,
    LegionnairesMittens = 12752,
    LegionnairesLeggings = 13003,
    LegionnairesStaff = 17128,
    LegionnairesScythe = 16780,
    DecurionsHammer = 17048,
    LegionnairesHarness = 12629,
    LegionnairesSubligar = 12881,
    DecurionsDagger = 16745,
    CenturionsAxe = 16712,
    CenturionsVisor = 12438,
    CenturionsScaleMail = 12566,
    CenturionsFingerGauntlets = 12694,
    CenturionsCuisses = 12822,
    CenturionsGreaves = 12950,
    CenturionsSword = 16806,
    LegionnairesCirclet = 13830,
    JuniorMusketeersTuck = 16516,
    IronMusketeersArmet = 12422,
    IronMusketeersGauntlets = 12678,
    IronMusketeersSabatons = 12934,
    IronMusketeersGambison = 13721,
    JuniorMusketeersChakram = 17283,
    MusketeersSword = 16529,
    IronMusketeersCuirass = 12550,
    IronMusketeersCuisses = 12806,
    MusketeersPole = 17129,
    MusketeerGun = 17253,
    FreeswordsBow = 17159,
    FreeswordsClub = 17028,
    FreeswordsBaghnakhs = 16442,
    FreeswordsSlops = 12915,
    FreeswordsStaff = 17130,
    MercenarysPole = 17103,
    MercenarysHachimaki = 12484,
    MercenarysGi = 12653,
    MercenarysTekko = 12719,
    MercenarysSitabaki = 12855,
    MercenarysKyahan = 12975,
    MercenarysKnife = 16746,
    MercenarysGreatsword = 16930,
    MercenaryCaptainsScythe = 16776,
    MercenaryCaptainsHeadgear = 12470,
    MercenaryCaptainsDoublet = 12598,
    MercenaryCaptainsGloves = 12726,
    MercenaryCaptainsHose = 12854,
    MercenaryCaptainsGaiters = 12982,
    MercenaryCaptainsKukri = 16747,
    CombatCastersDagger = 16463,
    CombatCastersCloak = 12614,
    CombatCastersMitts = 12743,
    CombatCastersSlacks = 12870,
    CombatCastersShoes = 12998,
    CombatCastersScimitar = 16807,
    CombatCastersAxe = 16669,
    TacticianMagiciansWand = 17082,
    TacticianMagiciansHat = 12478,
    TacticianMagiciansCoat = 12606,
    TacticianMagiciansCuffs = 12734,
    TacticianMagiciansSlops = 12862,
    TacticianMagiciansPigaches = 12990,
    TacticianMagiciansEspadon = 16810,
    TacticianMagiciansHooks = 16694,
    /// The Assault point shops' weapons and Nyzul Isle's Vigil weapons
    /// (`crate::assault`, `crate::nyzul`, `kept_gear`; LandSandBoat's
    /// `item_basic` ids), kept beside the save as re846's.
    YigitBulawa = 18408,
    ImperialBhuj = 18485,
    PahluwanPatas = 18365,
    StormTulwar = 17715,
    ImperialNeza = 18113,
    StormTabar = 17951,
    ImperialPole = 18583,
    Doombringer = 18388,
    Sayosamonji = 18417,
    Khanjar = 18025,
    Hotarumaru = 18435,
    ImperialGun = 18686,
    ImperialKaman = 18685,
    StormZaghnal = 18065,
    StormFife = 17851,
    SturdyAxe = 18492,
    BurningFists = 18753,
    Werebuster = 18851,
    MagesStaff = 18589,
    VorpalSword = 17742,
    Swordbreaker = 18003,
    BraveBlade = 17744,
    DeathSickle = 18944,
    DoubleAxe = 17956,
    DancingDagger = 18034,
    KillerBow = 18719,
    Windslicer = 18443,
    SasukeKatana = 18426,
    RadiantLance = 18120,
    ScepterStaff = 18590,
    Wightslayer = 17743,
    Quicksilver = 18720,
    MainGauche = 19102,
    ElderStaff = 18592,
    /// re906: the Bastok route's, Beans Ahoy's and WotG mission 31's
    /// rewards (LandSandBoat's `item_basic` ids, every stack 1, RARE).
    RepublicanSilverMedal = 16276,
    GoblinBelt = 15929,
    SuperReraiser = 5770,
    FourthStaff = 18613,
    AnglersCassoulet = 5704,
    VileElixir = 4174,
    VileElixirPlusOne = 4175,
    /// re847: the other withheld story rewards (LandSandBoat's
    /// `item_basic` ids), kept beside the save as re846's.
    SprintersShoes = 15754,
    HumeTunic = 12631,
    HumeVest = 12632,
    ElvaanJerkin = 12633,
    ElvaanBodice = 12634,
    TarutaruKaftan = 12635,
    MithranSeparates = 12636,
    GalkanSurcoat = 12637,
    HumeMGloves = 12754,
    ElvaanGloves = 12755,
    TarutaruMitts = 12756,
    MithranGauntlets = 12757,
    GalkanBracers = 12758,
    ElvaanGauntlets = 12759,
    HumeFGloves = 12760,
    HumeSlacks = 12883,
    HumePants = 12884,
    ElvaanMChausses = 12885,
    TarutaruBraccae = 12886,
    MithranLoincloth = 12887,
    GalkanBraguette = 12888,
    ElvaanFChausses = 12889,
    HumeMBoots = 13005,
    ElvaanMLedelsens = 13006,
    TarutaruClomps = 13007,
    MithranGaiters = 13008,
    GalkanSandals = 13009,
    HumeFBoots = 13010,
    ElvaanFLedelsens = 13011,
    WhiteBelt = 13184,
    SanDorianRing = 13495,
    WindurstianRing = 13496,
    BastokanRing = 13497,
    HiElixir = 4144,
    StarGlobe = 139,
    CarbonFishingRod = 17384,
    BastokanFlag = 182,
    WindurstianFlag = 183,
    AshuraNecklace = 13134,
    ImperialBronzePiece = 2184,
    ImperialSilverPiece = 2185,
    ImperialMythrilPiece = 2186,
    ImperialGoldPiece = 2187,
    DucalGuardsRing = 14657,
    TavnazianRing = 14672,
    RajasRing = 15543,
    SattvaRing = 15544,
    TamasRing = 15545,
    StaticEarring = 15962,
    MagneticEarring = 15963,
    HollowEarring = 15964,
    EtherealEarring = 15965,
    /// re847: Bonds That Never Die's Hatchet and Behemoth Horn.
    Hatchet = 1021,
    BehemothHorn = 883,
    /// re824: Trust ciphers the San d'Oria 2-3 legs hand over (retail item
    /// ids; LandSandBoat's Journey Abroad / Journey to Windurst), traded to
    /// a Trust giver to learn the alter ego.
    CipherSemih = 10157,
    CipherHalver = 10158,
    /// The alter ego ciphers Rhapsodies of Vana'diel hands over (retail
    /// item ids; LandSandBoat's rov mission rewards, `crate::rov::CIPHERS`)
    /// and Abquhbah's (LandSandBoat's Trust_Abquhbah).
    CipherLionII = 10159,
    CipherZeidII = 10160,
    CipherTenzenII = 10167,
    CipherPrisheII = 10168,
    CipherAbquhbah = 10169,
    CipherNashmeiraII = 10170,
    CipherLilisetteII = 10171,
    /// The alter ego ciphers the conquest guards sell for conquest points
    /// (LandSandBoat's overseer stock, `content/lsb/conquest-stock.tsv`).
    CipherRahal = 10139,
    CipherKukki = 10146,
    CipherMakki = 10180,
    /// The alter ego ciphers the Assault commanders sell for Assault
    /// points (LandSandBoat's `xi.assault.shops`, `crate::assault`).
    CipherOvjang = 10121,
    CipherMnejing = 10122,
    /// re817: the field drop items and the crystals (retail item ids;
    /// generated list, `drop_items`).
    GigasSocks = 497,
    YagudoNecklace = 498,
    GigasNecklace = 499,
    QuadavHelm = 501,
    GarlaigeKey = 502,
    Sheepskin = 505,
    CoeurlLeather = 506,
    GoblinMail = 507,
    GoblinHelm = 508,
    GoblinArmor = 510,
    GoblinMask = 511,
    Luminicloth = 529,
    CastleFloorPlans = 530,
    Lanolin = 531,
    DerflandHumus = 533,
    GausebitGrass = 534,
    BloodyRobe = 540,
    DhalmelSaliva = 541,
    WildRabbitTail = 542,
    BruisedStarfruit = 551,
    GoldOrcmask = 554,
    AhrimanLens = 557,
    ZeruhnSoot = 560,
    HerbSeeds = 572,
    VegetableSeeds = 573,
    FruitSeeds = 574,
    GrainSeeds = 575,
    Meteorite = 582,
    SmoothStone = 583,
    TornEpistle = 584,
    MuddyBarTab = 585,
    OddPostcard = 586,
    DampEnvelope = 587,
    QuadavBackplate = 596,
    FetichHead = 606,
    FetichTorso = 607,
    FetichArms = 608,
    FetichLegs = 609,
    SlimeOil = 637,
    CopperOre = 640,
    TinOre = 641,
    ZincOre = 642,
    IronOre = 643,
    MythrilOre = 644,
    DarksteelOre = 645,
    AdamanOre = 646,
    BrassIngot = 650,
    Beastcoin = 656,
    WhiteSteel = 677,
    OakLog = 699,
    MahoganyLog = 700,
    RosewoodLog = 701,
    EbonyLog = 702,
    PetrifiedLog = 703,
    MagnoliaLumber = 724,
    HickoryLumber = 725,
    SilverOre = 736,
    GoldOre = 737,
    PlatinumOre = 738,
    SilverIngot = 744,
    GoldIngot = 745,
    PlatinumIngot = 746,
    GoldBeastcoin = 748,
    MtlBeastcoin = 749,
    SilverBeastcoin = 750,
    FlintStone = 768,
    RedRock = 769,
    BlueRock = 770,
    YellowRock = 771,
    GreenRock = 772,
    TranslucentRock = 773,
    PurpleRock = 774,
    BlackRock = 775,
    WhiteRock = 776,
    Jadeite = 784,
    Ruby = 786,
    Pearl = 792,
    Painite = 797,
    Chrysoberyl = 801,
    Zircon = 805,
    SilkThread = 816,
    GrassThread = 817,
    CottonThread = 818,
    GrassCloth = 824,
    CottonCloth = 825,
    WoolCloth = 827,
    VelvetCloth = 828,
    SilkCloth = 829,
    SarutaCotton = 834,
    SpiderWeb = 838,
    CrawlerCocoon = 839,
    GiantBirdFthr = 842,
    GBirdPlume = 843,
    DhalmelLeather = 848,
    UndeadSkin = 849,
    SheepLeather = 850,
    RaptorSkin = 853,
    CockatriceSkin = 854,
    TigerLeather = 855,
    DhalmelHide = 857,
    WolfHide = 858,
    RamSkin = 859,
    CoeurlHide = 863,
    WyvernScales = 866,
    PugilScales = 868,
    BoneChip = 880,
    CrabShell = 881,
    SheepTooth = 882,
    Seashell = 888,
    BeetleShell = 889,
    GiantFemur = 893,
    BeetleJaw = 894,
    RamHorn = 895,
    ScorpionShell = 896,
    ScorpionClaw = 897,
    GiantFishBones = 904,
    ColdBone = 907,
    BeehiveChip = 912,
    Mercury = 914,
    CactuarNeedle = 916,
    Mistletoe = 918,
    BoyahdaMoss = 919,
    MalboroVine = 920,
    AhrimanTears = 921,
    DryadRoot = 923,
    FiendBlood = 924,
    GiantStinger = 925,
    CoeurlWhisker = 927,
    BeastmanBlood = 930,
    YuhtungaSulfur = 934,
    AhrimanWing = 935,
    PapakaGrass = 938,
    HecteyesEye = 939,
    RevivalRoot = 940,
    PoisonFlour = 952,
    TreantBulb = 953,
    MagicPotShard = 954,
    GolemShard = 955,
    Dahlia = 959,
    NueFang = 1012,
    DodoSkin = 1014,
    SandBatFang = 1015,
    RemiShell = 1016,
    ShamanGarlic = 1018,
    LufetSalt = 1019,
    RnpChestKey = 1027,
    DangrufChestKey = 1028,
    HorutotoChestKey = 1029,
    OrdelleChestKey = 1030,
    GusgenChestKey = 1031,
    ShakhramiChestKey = 1032,
    DavoiChestKey = 1033,
    BdxChestKey = 1034,
    OztrojaChestKey = 1035,
    DlkChestKey = 1036,
    FeiYinChestKey = 1037,
    EldChestKey = 1039,
    NestChestKey = 1040,
    GrlChestKey = 1041,
    DavoiCofferKey = 1042,
    BdxCofferKey = 1043,
    OztCofferKey = 1044,
    NestCofferKey = 1045,
    EldCofferKey = 1046,
    GrlCofferKey = 1047,
    UglCofferKey = 1049,
    KuftalCofferKey = 1051,
    QsdCofferKey = 1054,
    YagHolyWater = 1097,
    TavnaziaBell = 1098,
    ParasiteSkin = 1099,
    BagOfSeeds = 1105,
    Glittersand = 1107,
    QdvMageBlood = 1114,
    ManticoreHide = 1116,
    AnticanPauldron = 1118,
    TonberryCoat = 1119,
    AnticanRobe = 1121,
    WyvernSkin = 1122,
    ManticoreFang = 1123,
    WyvernWing = 1124,
    UggalepihKey = 1136,
    UnlitLantern = 1138,
    JudgmentKey = 1142,
    CursedKey = 1143,
    TonberryBoard = 1145,
    ElshimoMarble = 1146,
    AncientSalt = 1147,
    Shoalweed = 1148,
    StarSpinel = 1149,
    Item3LeafMandraBud = 1154,
    CrawlerCalculus = 1156,
    WanderingBulb = 1158,
    TonberryLantern = 1162,
    ManticoreHair = 1163,
    DollShard = 1165,
    HQCrabShell = 1193,
    NorthernFur = 1199,
    EasternPottery = 1200,
    DesertVenom = 1209,
    CactusStems = 1236,
    TreeCuttings = 1237,
    BeeLarvae = 1267,
    ArachneWeb = 1270,
    PigeonsBlood = 1271,
    AriochFang = 1272,
    AmemetSkin = 1275,
    TaffetaCloth = 1279,
    SarcenetCloth = 1280,
    CheviotCloth = 1281,
    FlaurosWhisker = 1282,
    BurningHktkEye = 1289,
    Illuminink = 1408,
    DriedMugwort = 1443,
    LacquerTreeLog = 1446,
    Granite = 1465,
    HQScpShell = 1473,
    XhifhutStrings = 1476,
    XhifhutBody = 1477,
    XhifhutBow = 1478,
    XhifhutHead = 1479,
    MermaidHands = 1482,
    RancorMantle = 1484,
    RancorGlobe = 1485,
    RancorTank = 1486,
    RedCryptex = 1528,
    DstEngraving = 1529,
    Item7KnotQuipu = 1530,
    GalkaFangSack = 1531,
    JadeCryptex = 1532,
    SilverEngraving = 1533,
    Item13KnotQuipu = 1535,
    TLeatherMissive = 1536,
    BLeatherMissive = 1537,
    RLeatherMissive = 1538,
    DLeatherMissive = 1540,
    BunnyFangSack = 1541,
    CLeatherMissive = 1543,
    HQCoeurlHide = 1591,
    CactuarRoot = 1592,
    FlytrapLeaf = 1617,
    TaurusHorn = 1620,
    TaurusWing = 1621,
    BugardTusk = 1622,
    BugardSkin = 1640,
    CtdlTapestry = 1662,
    ArnicaRoot = 1663,
    EasternGem = 1664,
    TreasuryGold = 1682,
    WardingOil = 1685,
    SoiledLetter = 1686,
    NyumomoDoll = 1706,
    EasternPaper = 1707,
    CounterfeitGil = 1708,
    NaphillePochette = 1709,
    FernansDiaries = 1710,
    CactusArm = 1817,
    Marble = 1836,
    SpectGoldenrod = 1844,
    Silica = 1888,
    FreshBlood = 1898,
    AnticanAcid = 1980,
    SkullLocust = 1981,
    KingLocust = 1982,
    MushrmLocust = 1983,
    SnappingMole = 1984,
    HelmetMole = 1985,
    BirdBlood = 2014,
    Loam = 2016,
    OvinnikHide = 2121,
    /// The Private First Class promotion's trade (`crate::assault`).
    ImpWing = 2163,
    MoldyBuckler = 2385,
    HoaryBattleHorn = 2386,
    FlickeringLantern = 2387,
    ForbiddenKey = 2490,
    HQdvChestplate = 2504,
    HQdvBackplate = 2505,
    LadybugWing = 2506,
    LycopodiumFlower = 2507,
    SlugEye = 2509,
    OrcHelmet = 2510,
    OrcPauldron = 2511,
    LynxHide = 2512,
    RafflesiaVine = 2513,
    RafflesiaPetal = 2514,
    SmilodonHide = 2518,
    YagudoKote = 2520,
    GnatWing = 2522,
    PeisteSkin = 2523,
    PeisteStinger = 2524,
    BottledPixie = 2525,
    RedOvenMitt = 2527,
    Obsidian = 2531,
    DhalmelHair = 2539,
    GoblinMessTin = 2542,
    GoblinWeel = 2543,
    DjinnAsh = 2549,
    YagudoGlue = 2558,
    Item108KnotQuipu = 2562,
    GnolePellets = 2565,
    DorterKey = 2567,
    BeechStrongbox = 2680,
    WillowStrongbox = 2685,
    CernunnosBulb = 2728,
    SeedspallLux = 2740,
    SeedspallLuna = 2741,
    SeedspallAstrum = 2742,
    /// The Sky gods' items (`crate::sky`; LandSandBoat item ids): what the
    /// called notorious monsters drop and what their ??? take, the seals
    /// the gods drop and the abjurations the Sky's notorious monsters drop.
    RoMaeveWater = 1195,
    DryadicAbjurationHands = 1316,
    DryadicAbjurationLegs = 1317,
    EarthenAbjurationHead = 1319,
    EarthenAbjurationFeet = 1323,
    AquarianAbjurationHead = 1324,
    AquarianAbjurationHands = 1326,
    AquarianAbjurationLegs = 1327,
    MartialAbjurationHands = 1331,
    WyrmalAbjurationFeet = 1338,
    NeptunalAbjurationHands = 1341,
    NeptunalAbjurationFeet = 1343,
    SealOfGenbu = 1404,
    SealOfByakko = 1406,
    SealOfSuzaku = 1407,
    GemOfTheSouth = 1420,
    Summerstone = 1421,
    GemOfTheWest = 1422,
    Autumnstone = 1423,
    GemOfTheNorth = 1424,
    Winterstone = 1425,
    LibationAbjuration = 1441,
    OblationAbjuration = 1442,
    Diorite = 2388,
    /// Dynamis's ancient currency (`crate::dynamis`; LandSandBoat item ids).
    TukukuWhiteshell = 1449,
    LungoNangoJadeshell = 1450,
    RimilalaStripeshell = 1451,
    OrdelleBronzepiece = 1452,
    MontiontSilverpiece = 1453,
    RanperreGoldpiece = 1454,
    OneByneBill = 1455,
    OneHundredByneBill = 1456,
    TenThousandByneBill = 1457,
    /// Dynamis's drops, pop items and the goblins' shop items
    /// (`crate::dynamis_spawns`, `crate::dynamis`; LandSandBoat item ids).
    DamascusIngot = 658,
    Twincoon = 1295,
    PieceOfAngelSkin = 1312,
    LockOfSirensHair = 1313,
    MammothTusk = 1458,
    SquareOfGriffonLeather = 1459,
    KohINoor = 1460,
    WootzIngot = 1461,
    PieceOfLancewoodLumber = 1462,
    ChronosTooth = 1463,
    LancewoodLog = 1464,
    PileOfRelicIron = 1466,
    ChunkOfRelicSteel = 1467,
    FlaskOfMarksmansOil = 1468,
    ChunkOfWootzOre = 1469,
    SparklingStone = 1470,
    InfinityCore = 1474,
    GriffonHide = 1516,
    GiantFrozenHead = 1517,
    ColossalSkull = 1518,
    FreshOrcLiver = 1519,
    JarOfGoblinGrease = 1520,
    VialOfSlimeJuice = 1521,
    ShardOfNecropsyche = 1589,
    BarbaricBijou = 3353,
    SteelwallBijou = 3354,
    DivineBijou = 3355,
    RovingBijou = 3356,
    LeeringBijou = 3357,
    ShroudedBijou = 3358,
    OdiousScale = 3380,
    SquareOfOdiousLeather = 3381,
    OdiousCryptex = 3382,
    OdiousStrongbox = 3383,
    OdiousCharm = 3384,
    OdiousBackscale = 3385,
    OdiousEngraving = 3386,
    OdiousLetterbox = 3387,
    OdiousNecklace = 3388,
    OdiousFeather = 3389,
    CanteenOfOdiousHolyWater = 3390,
    OdiousQuipu = 3391,
    OdiousCup = 3392,
    OdiousDie = 3393,
    OdiousMask = 3394,
    OdiousGrenade = 3395,
    OdiousSkull = 3400,
    OdiousHorn = 3401,
    VialOfOdiousBlood = 3402,
    OdiousPen = 3403,
    FiendishTomeChapter1 = 3404,
    FiendishTomeChapter2 = 3405,
    FiendishTomeChapter3 = 3406,
    FiendishTomeChapter4 = 3407,
    FiendishTomeChapter5 = 3408,
    FiendishTomeChapter6 = 3409,
    FiendishTomeChapter7 = 3410,
    FiendishTomeChapter8 = 3411,
    FiendishTomeChapter9 = 3412,
    FiendishTomeChapter10 = 3413,
    FiendishTomeChapter11 = 3414,
    FiendishTomeChapter12 = 3415,
    FiendishTomeChapter13 = 3416,
    FiendishTomeChapter14 = 3417,
    FiendishTomeChapter15 = 3418,
    FiendishTomeChapter16 = 3419,
    FiendishTomeChapter17 = 3420,
    FiendishTomeChapter18 = 3421,
    FiendishTomeChapter19 = 3422,
    FiendishTomeChapter20 = 3423,
    FiendishTomeChapter21 = 3424,
    FiendishTomeChapter22 = 3425,
    FiendishTomeChapter23 = 3426,
    FiendishTomeChapter24 = 3427,
    FiendishTomeChapter25 = 3428,
    FiendishTomeChapter26 = 3429,
    FiendishTomeChapter27 = 3430,
    FiendishTomeChapter28 = 3431,
    FiendishTomeChapter29 = 3432,
    FiendishTomeChapter30 = 3433,
    CreepersJuju = 3456,
    RevelatoryJuju = 3457,
    UndyingJuju = 3458,
    HeraldsJuju = 3459,
    NightmareLog = 3460,
    NightmareBud = 3461,
    FlaskOfNightmareWater = 3462,
    NightmareShank = 3463,
    NightmareRoast = 3464,
    NightmareLoin = 3465,
    NightmareChop = 3466,
    NightmareShell = 3467,
    VialOfNightmareBlood = 3468,
    NightmareShard = 3469,
    FiendishTomeIiChapter1 = 3470,
    FiendishTomeIiChapter2 = 3471,
    FiendishTomeIiChapter3 = 3472,
    FiendishTomeIiChapter4 = 3473,
    FiendishTomeIiChapter5 = 3474,
    FiendishTomeIiChapter6 = 3475,
    FiendishTomeIiChapter7 = 3476,
    FiendishTomeIiChapter8 = 3477,
    FiendishTomeIiChapter9 = 3478,
    FiendishTomeIiChapter10 = 3479,
    FiendishTomeIiChapter11 = 3480,
    FiendishTomeIiChapter12 = 3481,
    FiendishTomeIiChapter13 = 3482,
    FiendishTomeIiChapter14 = 3483,
    FiendishTomeIiChapter15 = 3484,
    FiendishTomeIiChapter16 = 3485,
    FiendishTomeIiChapter17 = 3486,
    ForgottenThought = 3493,
    ForgottenHope = 3494,
    ForgottenTouch = 3495,
    ForgottenJourney = 3496,
    ForgottenStep = 3497,
    VialOfUmbralMarrow = 3502,
    BottleOfCantarella = 4246,
    CopyOfGinuvasBattleTheory = 4248,
    CopyOfSchultzStratagems = 4249,
    OdorlessFungus = 5895,
    RedolentRoot = 5897,
    ShadescaleSkull = 5898,
    ShadescaleFemur = 5899,
    ShadescaleTalon = 5900,
    ShadescaleHeart = 5901,
    VialOfCagebeastBlood = 5902,
    VialOfSeaMonkVenom = 5903,
    /// Carried as Brigandish Blade's call only: the engine has no weapon
    /// definition for it, so it is not equipped.
    Curtana = 16575,
    /// The Sea's items (`crate::sea`; LandSandBoat item ids): the organs,
    /// chips and tissue its field monsters drop, and the Virtues, Deeds and
    /// Vices of the Jailers' chains.
    LuminianTissue = 1783,
    XzomitOrgan = 1785,
    AernOrgan = 1786,
    LuminionChip = 1819,
    FourthVirtue = 1848,
    DeedOfPlacidity = 1851,
    SecondVirtue = 1853,
    DeedOfModeration = 1854,
    HQXzomitOrgan = 1855,
    GhrahMChip = 1872,
    HQAernOrgan = 1900,
    ViceOfAntipathy = 1901,
    ViceOfAvarice = 1902,
    /// The rest of the Sea's chains and Seiryu's and Kirin's (`crate::sea`,
    /// `crate::sky`; LandSandBoat item ids): the organs, Virtues, Deed, Vice,
    /// Auras and Sins of the Sea, the Sky's gem, stone and seal and the
    /// abjurations Seiryu and Kirin drop.
    DryadicAbjurationHead = 1314,
    DryadicAbjurationBody = 1315,
    MartialAbjurationHead = 1329,
    WyrmalAbjurationHands = 1336,
    WyrmalAbjurationLegs = 1337,
    NeptunalAbjurationBody = 1340,
    SealOfSeiryu = 1405,
    GemOfTheEast = 1418,
    Springstone = 1419,
    PhuaboOrgan = 1784,
    HpemdeOrgan = 1787,
    YovraOrgan = 1788,
    EuvhiOrgan = 1818,
    FifthVirtue = 1847,
    SixthVirtue = 1849,
    FirstVirtue = 1850,
    HQPhuaboOrgan = 1852,
    ThirdVirtue = 1856,
    DeedOfSensibility = 1870,
    HQHpemdeOrgan = 1871,
    HQEuvhiOrgan = 1899,
    ViceOfAspersion = 1903,
    AuraOfAdulation = 1911,
    AuraOfVoracity = 1912,
    SinOfIndignation = 1913,
    SinOfIndolence = 1914,
    SinOfIndulgence = 1915,
    SinOfInvidiousness = 1916,
    SinOfInsolence = 1917,
    SinOfInfatuation = 1918,
    SinOfIntemperance = 1919,
    OrcArmorPlate = 2757,
    QuadavBackscale = 2758,
    YagudoCaulk = 2759,
    MagickedBlood = 2777,
    EbonPigment = 2808,
    FuriaPigment = 2809,
    AptantPrimus = 2811,
    AptantAecus = 2812,
    AptantDurus = 2813,
    AptantBellum = 2814,
    AptantArkhe = 2815,
    AptantTachus = 2816,
    AptantPera = 2817,
    AptantIshis = 2818,
    AptantFyrst = 2819,
    AptantGeoc = 2820,
    AptantHaelan = 2821,
    AptantSecan = 2822,
    MandraScale = 2826,
    HerensugueSkin = 2828,
    ThunderCoral = 2833,
    ImmortalMolt = 2834,
    RatatoskrPelt = 2837,
    EphemeralCloth = 2838,
    CoquecigrSkin = 2839,
    AramidFiber = 2845,
    BlueJasper = 2847,
    Bukktooth = 2851,
    MalebolgeMand = 2853,
    EnsangCloth = 2856,
    TTamaHagane = 2857,
    LambentScale = 2874,
    RMuttonChop = 2892,
    GBlkTigerFang = 2893,
    TrophyShield = 2894,
    OversizedSock = 2895,
    MassiveArmband = 2896,
    TrInsectWing = 2897,
    PiceousScale = 2898,
    GiantAgaricus = 2901,
    FilthyGnoleClaw = 2902,
    EftBlood = 2903,
    GSlugEyestalk = 2904,
    MoonglowCloth = 2905,
    RottingEyeball = 2906,
    Oblivispore = 2908,
    SnakeskinMoss = 2909,
    GtBugardTusk = 2912,
    BlHecteye = 2917,
    BloodyFang = 2919,
    VScorpStinger = 2921,
    CtriceTailmeat = 2923,
    ShkWhisker = 2924,
    MarvinsPelage = 2935,
    ChasmicStinger = 2936,
    KeeshaPamama = 2941,
    SanguineSpike = 2961,
    ManigordoTusk = 2975,
    PunchBug = 2977,
    UndyingOoze = 3075,
    BoneChips = 3076,
    WailingRags = 3077,
    CrackedDrgscale = 3078,
    ExtEyestalk = 3080,
    CoeurlRound = 3081,
    WitheredBud = 3082,
    MnglCkSkin = 3083,
    GreatRoot = 3084,
    MoltScraps = 3086,
    AvianRemex = 3088,
    HdRaptorSkin = 3091,
    HQCrabMeat = 3093,
    BlkRabbitTail = 3097,
    GnrTaurusHorn = 3098,
    MoonbeamClam = 3100,
    BlackWhisker = 3103,
    FortuneWing = 3105,
    DjinnAshes = 3106,
    Shockshroom = 3107,
    HQRabbitHide = 3109,
    RvgSealHd = 3110,
    TantraSealHd = 3111,
    GoetiaSealHd = 3113,
    EstqSealHd = 3114,
    RaidSealHd = 3115,
    CreedSealHd = 3116,
    FerineSealHd = 3118,
    AoidSealHd = 3119,
    SylvanSealHd = 3120,
    IgaSealHd = 3122,
    LncrSealHd = 3123,
    CallerSealHd = 3124,
    NvrchSealHd = 3126,
    CirqueSealHd = 3127,
    CharisSealHd = 3128,
    SvntSealHd = 3129,
    OrisonSealLg = 3172,
    GoetiaSealLg = 3173,
    EstqSealLg = 3174,
    CreedSealLg = 3176,
    AoidSealLg = 3179,
    SylvanSealLg = 3180,
    MaviSealLg = 3185,
    SvntSealLg = 3189,
    TantraSealFt = 3191,
    AoidSealFt = 3199,
    LncrSealFt = 3203,
    SvntSealFt = 3209,
    ArdorJewel = 3216,
    ArdorCard = 3217,
    TigerKingHide = 3232,
    SandyShard = 3235,
    SmolderingArm = 3236,
    SandCakedFang = 3237,
    HQDhalmelHide = 3238,
    HQCktriceSkin = 3240,
    LadybirdLeaf = 3241,
    HQScorpnClaw = 3242,
    SabulousClay = 3243,
    GearFluid = 3251,
    GelidArm = 3252,
    HQBTigerHide = 3259,
    BubblingOil = 3265,
    DarkflameArm = 3266,
    DecayingMolar = 3269,
    HQPugilScale = 3270,
    FayTeardrop = 3271,
    GoblinRope = 3273,
    GoblinOil = 3274,
    /// Abyssea's pop items (`crate::abyssea_nms`; LandSandBoat item ids): the
    /// items the ??? of six Abyssea areas take that the catalog lacked.
    DriedChigoe = 2891,
    WinterPukEgg = 2899,
    BugEatenHat = 2900,
    TinyMorbolVine = 2907,
    ArmDragonhorn = 2910,
    RippedEftSkin = 2911,
    CloudedLens = 2913,
    MurmuringGlob = 2914,
    HQCliWing = 2915,
    HQLimPincer = 2916,
    BalefulSkull = 2918,
    AlkalineHumus = 2920,
    EftEgg = 2922,
    ResilientMane = 2925,
    MoaningVestige = 2926,
    ShriveledWing = 2945,
    TarnishedPincer = 2946,
    ExorcisedSkull = 2947,
    AcidicHumus = 2948,
    QuivEftEgg = 2949,
    SmoothWhisker = 2950,
    WitheredCocoon = 3072,
    ErucaEgg = 3073,
    GoryPincer = 3079,
    TablillaMercury = 3230,
    SharabhaHide = 3231,
    VadleanyFluid = 3233,
    OasisWater = 3234,
    PuppetsBlood = 3239,
    GiantMistletoe = 3244,
    TeekessFragment = 3260,
    MinarujaSkull = 3261,
    JaculusWing = 3262,
    NaiadsLock = 3263,
    GoblinGunpowder = 3264,
    PursuersWing = 3267,
    HQWivreHide = 3268,
    UnseelieEye = 3272,
    CeladonYggrete = 3960,
    /// Limbus's crate loot and Ancient Beastcoins (`crate::limbus_sectors`;
    /// LandSandBoat item ids): the coins, chips, materials and Omega's parts
    /// of its sectors' crates and monsters.
    AncientBeastcoin = 1875,
    ArgyroRivet = 1931,
    AncientBrassIngot = 1933,
    BenedictYarn = 1935,
    DiabolicYarn = 1937,
    CardinalCloth = 1939,
    LightFilament = 1941,
    WhiteRivet = 1943,
    BlackRivet = 1945,
    FetidLanolin = 1947,
    BrownDoeskin = 1949,
    CharcoalCotton = 1951,
    Kurogane = 1953,
    EbonyLacquer = 1955,
    BlueRivet = 1957,
    AstralLeather = 1959,
    MagentaChip = 1988,
    MetalChip = 2127,
    FlameshunCloth = 2657,
    CanvasToile = 2659,
    CorduroyCloth = 2661,
    GoldStud = 2715,
    ElectrumStud = 2717,
    IvoryChip = 1904,
    ScarletChip = 1905,
    EmeraldChip = 1906,
    SilverChip = 1907,
    CeruleanChip = 1908,
    SmaltChip = 1909,
    SmokyChip = 1910,
    UltimasCerebrum = 1920,
    UltimasHeart = 1921,
    UltimasClaw = 1922,
    UltimasLeg = 1923,
    UltimasTail = 1924,
    OmegasEye = 1925,
    OmegasHeart = 1926,
    OmegasForeleg = 1927,
    OmegasHindLeg = 1928,
    OmegasTail = 1929,
    EcarlateCloth = 1930,
    UtopianGoldThread = 1932,
    BenedictSilk = 1934,
    DiabolicSilk = 1936,
    RubySilkThread = 1938,
    SuppleSkin = 1940,
    SnowyCermet = 1942,
    DarkOrichalcum = 1944,
    SmaltLeather = 1946,
    CoiledYarn = 1948,
    ChameleonYarn = 1950,
    ScarletOdoshi = 1952,
    PlaitedCord = 1954,
    CobaltMythrilSheet = 1956,
    GlitteringYarn = 1958,
    OrchidChip = 1986,
    CharcoalChip = 1987,
    LuminianThread = 2656,
    SilkwormThread = 2658,
    PantinWire = 2660,
    FiletLace = 2714,
    Brilliantine = 2716,
    /// Rhapsodies of Vana'diel's Set Free (`crate::rov`; LandSandBoat item
    /// ids): the items Abelard and Ekokoko take (outside the owned item
    /// tables the windows bake).
    BeePollen = 9082,
    MandraDewdrop = 9083,
    FireCrystal = 4096,
    IceCrystal = 4097,
    WindCrystal = 4098,
    EarthCrystal = 4099,
    LightningCrystal = 4100,
    WaterCrystal = 4101,
    LightCrystal = 4102,
    DarkCrystal = 4103,
    FireCluster = 4104,
    IceCluster = 4105,
    WindCluster = 4106,
    EarthCluster = 4107,
    LightningCluster = 4108,
    WaterCluster = 4109,
    LightCluster = 4110,
    DarkCluster = 4111,
    PoisonPotion = 4157,
    VenomPotion = 4158,
    Vitriol = 4171,
    ElshimoFrog = 4290,
    CrawlerEgg = 4357,
    HareMeat = 4358,
    DhalmelMeat = 4359,
    LizardEgg = 4362,
    LaTheineCbg = 4366,
    Item2LeafMandraBud = 4368,
    Item4LeafMandraBud = 4369,
    Honey = 4370,
    GSheepMeat = 4372,
    Woozyshroom = 4373,
    Danceshroom = 4375,
    SelbinaMilk = 4378,
    KingTruffle = 4386,
    WildOnion = 4387,
    LandCrabMeat = 4400,
    Thundermelon = 4412,
    KazhamPineapl = 4432,
    CockatriceMeat = 4435,
    RarabTail = 4444,
    Puffball = 4448,
    Pamamas = 4468,
    ShallShell = 4484,
    RoyalJelly = 4508,
    DistilledWater = 4509,
    SheepJerky = 4518,
    MarysMilk = 4527,
    BirdEgg = 4570,
    WildPamamas = 4596,
    WildMelon = 4597,
    WarmEgg = 4602,
    AbsorbVIT = 4876,
    AbsorbAGI = 4877,
    AbsorbINT = 4878,
    ElshimoCoconut = 5187,
    DiatrymaMeat = 5209,
    LynxMeat = 5667,
    SmilodonLiver = 5668,
    Agaricus = 5680,
    PurplePolypore = 5682,
    GraubgLettuce = 5688,
    CYggShardII = 6012,
    CYggShardIV = 6014,
    IndiPoison = 6074,
}
impl Item {
    pub fn testimony_job(self) -> Option<crate::jobs::Job> {
        match self {
            Self::BardTestimony => Some(crate::jobs::Job::Bard),
            Self::NinjaTestimony => Some(crate::jobs::Job::Ninja),
            Self::BlueMageTestimony => Some(crate::jobs::Job::BlueMage),
            Self::CorsairTestimony => Some(crate::jobs::Job::Corsair),
            Self::DancerTestimony => Some(crate::jobs::Job::Dancer),
            Self::ScholarTestimony => Some(crate::jobs::Job::Scholar),
            Self::BeastmasterTestimony => Some(crate::jobs::Job::Beastmaster),
            Self::DragoonTestimony => Some(crate::jobs::Job::Dragoon),
            Self::PuppetmasterTestimony => Some(crate::jobs::Job::Puppetmaster),
            Self::SummonerTestimony => Some(crate::jobs::Job::Summoner),
            Self::WarriorTestimony => Some(crate::jobs::Job::Warrior),
            Self::MonkTestimony => Some(crate::jobs::Job::Monk),
            Self::WhiteMageTestimony => Some(crate::jobs::Job::WhiteMage),
            Self::BlackMageTestimony => Some(crate::jobs::Job::BlackMage),
            Self::RedMageTestimony => Some(crate::jobs::Job::RedMage),
            Self::ThiefTestimony => Some(crate::jobs::Job::Thief),
            Self::PaladinTestimony => Some(crate::jobs::Job::Paladin),
            Self::RangerTestimony => Some(crate::jobs::Job::Ranger),
            Self::SamuraiTestimony => Some(crate::jobs::Job::Samurai),
            Self::DarkKnightTestimony => Some(crate::jobs::Job::DarkKnight),
            _ => None,
        }
    }
    pub fn stars_rare(self) -> bool {
        self.testimony_job().is_some()
            || crate::bard_items::is_artifact(self)
            // The Vigil weapons (LandSandBoat `item_basic`: RARE), whose
            // weapon skill points are kept per weapon (`weapon_points`).
            || crate::weapon_points::row(self).is_some()
            || matches!(
                self,
                Self::FullmetalBullet
                    | Self::SanDorianRing
                    | Self::WindurstianRing
                    | Self::BastokanRing
                    | Self::JeunoanFlag
                    | Self::BastokanFlag
                    | Self::WindurstianFlag
                    | Self::DucalGuardsRing
                    | Self::TavnazianRing
                    | Self::RajasRing
                    | Self::SattvaRing
                    | Self::TamasRing
                    | Self::StaticEarring
                    | Self::MagneticEarring
                    | Self::HollowEarring
                    | Self::EtherealEarring
                    | Self::CarbuncleRuby
                    | Self::KukulcanStaff
                    | Self::EvokersHorn
                    | Self::EvokersDoublet
                    | Self::EvokersBracers
                    | Self::EvokersSpats
                    | Self::EvokersPigaches
                    | Self::Peregrine
                    | Self::DrachenArmet
                    | Self::DrachenMail
                    | Self::DrachenGloves
                    | Self::DrachenBrais
                    | Self::DrachenGreaves
                    | Self::BarbaroiAxe
                    | Self::BeastHelm
                    | Self::BeastJackcoat
                    | Self::BeastGloves
                    | Self::BeastTrousers
                    | Self::BeastGaiters
                    | Self::HarvestEarring
                    | Self::HeimsEarring
                    | Self::KshamaRingFour
                    | Self::InstantWarp
                    | Self::SanDorianFlag
                    | Self::ImperialStandard
                    | Self::BalrahnsRing
                    | Self::UlthalamsRing
                    | Self::JalzahnsRing
                    | Self::GloryCrown
                    | Self::PrelateKey
                    | Self::GhelsbaChestKey
                    | Self::PalboroughChestKey
                    | Self::GiddeusChestKey
            )
    }

    /// re846: items the builds before re846 refuse in a bag (v117/v118
    /// check every inventory id). They are held in play and kept beside a
    /// save or journal (`world_host::extras`), never in it.
    pub const BESIDE: [Item; 243] = [
        Item::Elixir,
        Item::FullmetalBullet,
        Item::AdamanIngot,
        Item::JeunoanFlag,
        Item::SprintersShoes,
        Item::HiElixir,
        Item::StarGlobe,
        Item::CarbonFishingRod,
        Item::BastokanFlag,
        Item::WindurstianFlag,
        Item::AshuraNecklace,
        Item::ImperialBronzePiece,
        Item::ImperialSilverPiece,
        Item::ImperialMythrilPiece,
        Item::ImperialGoldPiece,
        Item::DucalGuardsRing,
        Item::TavnazianRing,
        Item::RajasRing,
        Item::SattvaRing,
        Item::TamasRing,
        Item::StaticEarring,
        Item::MagneticEarring,
        Item::HollowEarring,
        Item::EtherealEarring,
        Item::Hatchet,
        Item::BehemothHorn,
        Item::MolybdenumIngot,
        Item::OrichalcumIngot,
        Item::AngelSkinOrb,
        Item::SquareOfFoulard,
        Item::OxbloodOrb,
        Item::Lilac,
        Item::GoliathWorm,
        Item::IcarusWing,
        Item::RamStaff,
        // re906.
        Item::RepublicanSilverMedal,
        Item::GoblinBelt,
        Item::SuperReraiser,
        Item::FourthStaff,
        Item::AnglersCassoulet,
        Item::VileElixir,
        Item::VileElixirPlusOne,
        // The Assault gear.
        Item::StoicEarring,
        Item::UnfetteredRing,
        Item::TemperedChain,
        Item::PotentBelt,
        Item::MiraculousCape,
        Item::AmirKolluks,
        Item::PahluwanQalansuwa,
        Item::YigitSeraweels,
        Item::AntivenomEarring,
        Item::EbullientRing,
        Item::EnlightenedChain,
        Item::SpectralBelt,
        Item::BullseyeCape,
        Item::YigitGages,
        Item::AmirBoots,
        Item::PahluwanSeraweels,
        Item::InsomniaEarring,
        Item::HaleRing,
        Item::ChivalrousChain,
        Item::PreciseBelt,
        Item::IntensifyingCape,
        Item::PahluwanDastanas,
        Item::YigitCrackows,
        Item::AmirKorazin,
        Item::VisionEarring,
        Item::UnyieldingRing,
        Item::FortifiedChain,
        Item::ResoluteBelt,
        Item::BushidoCape,
        Item::AmirPuggaree,
        Item::PahluwanCrackows,
        Item::YigitGomlek,
        Item::VelocityEarring,
        Item::GarrulousRing,
        Item::GrandioseChain,
        Item::HurlingBelt,
        Item::InvigoratingCape,
        Item::YigitTurban,
        Item::AmirDirs,
        Item::PahluwanKhazagand,
        // The Assault and Vigil weapons.
        Item::YigitBulawa,
        Item::ImperialBhuj,
        Item::PahluwanPatas,
        Item::StormTulwar,
        Item::ImperialNeza,
        Item::StormTabar,
        Item::ImperialPole,
        Item::Doombringer,
        Item::Sayosamonji,
        Item::Khanjar,
        Item::Hotarumaru,
        Item::ImperialGun,
        Item::ImperialKaman,
        Item::StormZaghnal,
        Item::StormFife,
        Item::SturdyAxe,
        Item::BurningFists,
        Item::Werebuster,
        Item::MagesStaff,
        Item::VorpalSword,
        Item::Swordbreaker,
        Item::BraveBlade,
        Item::DeathSickle,
        Item::DoubleAxe,
        Item::DancingDagger,
        Item::KillerBow,
        Item::Windslicer,
        Item::SasukeKatana,
        Item::RadiantLance,
        Item::ScepterStaff,
        Item::Wightslayer,
        Item::Quicksilver,
        Item::MainGauche,
        Item::ElderStaff,
        // The conquest gear.
        Item::RoyalArchersLongbow,
        Item::RoyalArchersSword,
        Item::RoyalFootmansBandana,
        Item::RoyalFootmansGloves,
        Item::RoyalFootmansBoots,
        Item::RoyalArchersCesti,
        Item::RoyalFootmansTunic,
        Item::RoyalSpearmansSpear,
        Item::RoyalFootmansVest,
        Item::RoyalFootmansTrousers,
        Item::RoyalSpearmansHorn,
        Item::RoyalFootmansClogs,
        Item::RoyalSquiresHalberd,
        Item::RoyalSquiresHelm,
        Item::RoyalSquiresMufflers,
        Item::RoyalSquiresSollerets,
        Item::RoyalSquiresDagger,
        Item::RoyalSquiresMace,
        Item::RoyalSwordsmansBlade,
        Item::RoyalSquiresChainmail,
        Item::RoyalSquiresBreeches,
        Item::RoyalSquiresRobe,
        Item::RoyalKnightArmyLance,
        Item::TempleKnightArmySword,
        Item::RoyalKnightsMufflers,
        Item::RoyalKnightsSollerets,
        Item::RoyalKnightsBelt,
        Item::RoyalKnightsCloak,
        Item::LegionnairesKnuckles,
        Item::LegionnairesCrossbow,
        Item::LegionnairesAxe,
        Item::LegionnairesCap,
        Item::LegionnairesMittens,
        Item::LegionnairesLeggings,
        Item::LegionnairesStaff,
        Item::LegionnairesScythe,
        Item::DecurionsHammer,
        Item::LegionnairesHarness,
        Item::LegionnairesSubligar,
        Item::DecurionsDagger,
        Item::CenturionsAxe,
        Item::CenturionsVisor,
        Item::CenturionsScaleMail,
        Item::CenturionsFingerGauntlets,
        Item::CenturionsCuisses,
        Item::CenturionsGreaves,
        Item::CenturionsSword,
        Item::LegionnairesCirclet,
        Item::JuniorMusketeersTuck,
        Item::IronMusketeersArmet,
        Item::IronMusketeersGauntlets,
        Item::IronMusketeersSabatons,
        Item::IronMusketeersGambison,
        Item::JuniorMusketeersChakram,
        Item::MusketeersSword,
        Item::IronMusketeersCuirass,
        Item::IronMusketeersCuisses,
        Item::MusketeersPole,
        Item::MusketeerGun,
        Item::FreeswordsBow,
        Item::FreeswordsClub,
        Item::FreeswordsBaghnakhs,
        Item::FreeswordsSlops,
        Item::FreeswordsStaff,
        Item::MercenarysPole,
        Item::MercenarysHachimaki,
        Item::MercenarysGi,
        Item::MercenarysTekko,
        Item::MercenarysSitabaki,
        Item::MercenarysKyahan,
        Item::MercenarysKnife,
        Item::MercenarysGreatsword,
        Item::MercenaryCaptainsScythe,
        Item::MercenaryCaptainsHeadgear,
        Item::MercenaryCaptainsDoublet,
        Item::MercenaryCaptainsGloves,
        Item::MercenaryCaptainsHose,
        Item::MercenaryCaptainsGaiters,
        Item::MercenaryCaptainsKukri,
        Item::CombatCastersDagger,
        Item::CombatCastersCloak,
        Item::CombatCastersMitts,
        Item::CombatCastersSlacks,
        Item::CombatCastersShoes,
        Item::CombatCastersScimitar,
        Item::CombatCastersAxe,
        Item::TacticianMagiciansWand,
        Item::TacticianMagiciansHat,
        Item::TacticianMagiciansCoat,
        Item::TacticianMagiciansCuffs,
        Item::TacticianMagiciansSlops,
        Item::TacticianMagiciansPigaches,
        Item::TacticianMagiciansEspadon,
        Item::TacticianMagiciansHooks,
        // The starter outfits, the Monk's White Belt and the nation rings
        // (`crate::starter_outfit`).
        Item::HumeTunic,
        Item::HumeVest,
        Item::ElvaanJerkin,
        Item::ElvaanBodice,
        Item::TarutaruKaftan,
        Item::MithranSeparates,
        Item::GalkanSurcoat,
        Item::HumeMGloves,
        Item::ElvaanGloves,
        Item::TarutaruMitts,
        Item::MithranGauntlets,
        Item::GalkanBracers,
        Item::ElvaanGauntlets,
        Item::HumeFGloves,
        Item::HumeSlacks,
        Item::HumePants,
        Item::ElvaanMChausses,
        Item::TarutaruBraccae,
        Item::MithranLoincloth,
        Item::GalkanBraguette,
        Item::ElvaanFChausses,
        Item::HumeMBoots,
        Item::ElvaanMLedelsens,
        Item::TarutaruClomps,
        Item::MithranGaiters,
        Item::GalkanSandals,
        Item::HumeFBoots,
        Item::ElvaanFLedelsens,
        Item::WhiteBelt,
        Item::SanDorianRing,
        Item::WindurstianRing,
        Item::BastokanRing,
        Item::OnionKnife,
    ];
    pub fn kept_beside(self) -> bool {
        Self::BESIDE.contains(&self)
    }
    /// re847: a kept item's LandSandBoat stack (`item_basic`; one
    /// copy when RARE), `None` for every other item.
    pub fn kept_stack(self) -> Option<u16> {
        match self {
            Item::AdamanIngot | Item::BehemothHorn => Some(12),
            Item::MolybdenumIngot
            | Item::OrichalcumIngot
            | Item::AngelSkinOrb
            | Item::SquareOfFoulard
            | Item::OxbloodOrb
            | Item::Lilac
            | Item::GoliathWorm
            | Item::IcarusWing => Some(12),
            Item::Hatchet => Some(99),
            Item::ImperialBronzePiece
            | Item::ImperialSilverPiece
            | Item::ImperialMythrilPiece
            | Item::ImperialGoldPiece => Some(99),
            i if i.kept_beside() => Some(1),
            _ => None,
        }
    }

    pub fn real_scroll(self) -> Option<crate::spellbook::Scroll> {
        crate::spellbook::Scroll::decode(self as u32).ok()
    }
    pub fn decode(id: u32) -> Result<Self, String> {
        match id {
            4976 => Ok(Self::FoeRequiemScroll),
            4977 => Ok(Self::FoeRequiemIIScroll),
            4978 => Ok(Self::FoeRequiemIIIScroll),
            4979 => Ok(Self::FoeRequiemIVScroll),
            4980 => Ok(Self::FoeRequiemVScroll),
            4981 => Ok(Self::FoeRequiemVIScroll),
            4984 => Ok(Self::HordeLullabyScroll),
            4986 => Ok(Self::ArmysPaeonScroll),
            4987 => Ok(Self::ArmysPaeonIIScroll),
            4988 => Ok(Self::ArmysPaeonIIIScroll),
            4989 => Ok(Self::ArmysPaeonIVScroll),
            4990 => Ok(Self::ArmysPaeonVScroll),
            4994 => Ok(Self::MagesBalladScroll),
            4995 => Ok(Self::MagesBalladIIScroll),
            4997 => Ok(Self::KnightsMinneScroll),
            4998 => Ok(Self::KnightsMinneIIScroll),
            4999 => Ok(Self::KnightsMinneIIIScroll),
            5000 => Ok(Self::KnightsMinneIVScroll),
            5002 => Ok(Self::ValorMinuetScroll),
            5003 => Ok(Self::ValorMinuetIIScroll),
            5004 => Ok(Self::ValorMinuetIIIScroll),
            5005 => Ok(Self::ValorMinuetIVScroll),
            5007 => Ok(Self::SwordMadrigalScroll),
            5008 => Ok(Self::BladeMadrigalScroll),
            5009 => Ok(Self::HuntersPreludeScroll),
            5010 => Ok(Self::ArchersPreludeScroll),
            5011 => Ok(Self::SheepfoeMamboScroll),
            5012 => Ok(Self::DragonfoeMamboScroll),
            5013 => Ok(Self::FowlAubadeScroll),
            5014 => Ok(Self::HerbPastoralScroll),
            5016 => Ok(Self::ShiningFantasiaScroll),
            5017 => Ok(Self::ScopsOperettaScroll),
            5018 => Ok(Self::PuppetsOperettaScroll),
            5020 => Ok(Self::GoldCapriccioScroll),
            5022 => Ok(Self::WardingRoundScroll),
            5023 => Ok(Self::GoblinGavotteScroll),
            5027 => Ok(Self::AdvancingMarchScroll),
            5028 => Ok(Self::VictoryMarchScroll),
            5029 => Ok(Self::BattlefieldElegyScroll),
            5030 => Ok(Self::CarnageElegyScroll),
            5032 => Ok(Self::SinewyEtudeScroll),
            5033 => Ok(Self::DextrousEtudeScroll),
            5034 => Ok(Self::VivaciousEtudeScroll),
            5035 => Ok(Self::QuickEtudeScroll),
            5036 => Ok(Self::LearnedEtudeScroll),
            5037 => Ok(Self::SpiritedEtudeScroll),
            5038 => Ok(Self::EnchantingEtudeScroll),
            5039 => Ok(Self::HerculeanEtudeScroll),
            5040 => Ok(Self::UncannyEtudeScroll),
            5041 => Ok(Self::VitalEtudeScroll),
            5042 => Ok(Self::SwiftEtudeScroll),
            5043 => Ok(Self::SageEtudeScroll),
            5044 => Ok(Self::LogicalEtudeScroll),
            5045 => Ok(Self::BewitchingEtudeScroll),
            5046 => Ok(Self::FireCarolScroll),
            5047 => Ok(Self::IceCarolScroll),
            5048 => Ok(Self::WindCarolScroll),
            5049 => Ok(Self::EarthCarolScroll),
            5050 => Ok(Self::LightningCarolScroll),
            5051 => Ok(Self::WaterCarolScroll),
            5052 => Ok(Self::LightCarolScroll),
            5053 => Ok(Self::DarkCarolScroll),
            5062 => Ok(Self::FireThrenodyScroll),
            5063 => Ok(Self::IceThrenodyScroll),
            5064 => Ok(Self::WindThrenodyScroll),
            5065 => Ok(Self::EarthThrenodyScroll),
            5066 => Ok(Self::LtngThrenodyScroll),
            5067 => Ok(Self::WaterThrenodyScroll),
            5068 => Ok(Self::LightThrenodyScroll),
            5069 => Ok(Self::DarkThrenodyScroll),
            5070 => Ok(Self::MagicFinaleScroll),
            5071 => Ok(Self::FoeLullabyScroll),
            5072 => Ok(Self::GoddessHymnusScroll),
            5073 => Ok(Self::ChocoboMazurkaScroll),
            5074 => Ok(Self::MaidensVirelaiScroll),
            5075 => Ok(Self::RaptorMazurkaScroll),
            17345 => Ok(Self::Flute),
            17344 => Ok(Self::Cornette),
            17347 => Ok(Self::Piccolo),
            17351 => Ok(Self::Gemshorn),
            17346 => Ok(Self::SirenFlute),
            17348 => Ok(Self::Traversiere),
            17352 => Ok(Self::Horn),
            17350 => Ok(Self::AngelsFlute),
            17361 => Ok(Self::Crumhorn),
            17362 => Ok(Self::Shofar),
            17353 => Ok(Self::MapleHarp),
            17354 => Ok(Self::Harp),
            17355 => Ok(Self::RoseHarp),
            17356 => Ok(Self::LamiaHarp),
            17357 => Ok(Self::EbonyHarp),
            17359 => Ok(Self::MythicHarp),
            17364 => Ok(Self::CytharaAnglica),
            16766 => Ok(Self::PaperKnife),
            13857 => Ok(Self::ChoralRoundlet),
            12647 => Ok(Self::ChoralJstcorps),
            13970 => Ok(Self::ChoralCuffs),
            14223 => Ok(Self::ChoralCannions),
            14098 => Ok(Self::ChoralSlippers),
            1435 => Ok(Self::BardTestimony),
            1438 => Ok(Self::NinjaTestimony),
            2331 => Ok(Self::BlueMageTestimony),
            2332 => Ok(Self::CorsairTestimony),
            2556 => Ok(Self::DancerTestimony),
            2557 => Ok(Self::ScholarTestimony),
            17717 => Ok(Self::ImmortalsScimitar),
            15265 => Ok(Self::MagusKeffiyeh),
            14521 => Ok(Self::MagusJubbah),
            14928 => Ok(Self::MagusBazubands),
            15600 => Ok(Self::MagusShalwar),
            15684 => Ok(Self::MagusCharuqs),
            18311 => Ok(Self::Yoshimitsu),
            18702 => Ok(Self::TrumpGun),
            15266 => Ok(Self::CorsairsTricorne),
            14522 => Ok(Self::CorsairsFrac),
            14929 => Ok(Self::CorsairsGants),
            15601 => Ok(Self::CorsairsCulottes),
            15685 => Ok(Self::CorsairsBottes),
            19203 => Ok(Self::WarHoop),
            16138 => Ok(Self::DancersTiara),
            14578 => Ok(Self::DancersCasaque),
            15002 => Ok(Self::DancersBangles),
            15659 => Ok(Self::DancersTights),
            15746 => Ok(Self::DancersToeShoes),
            16140 => Ok(Self::ScholarsMortarboard),
            14580 => Ok(Self::ScholarsGown),
            15004 => Ok(Self::ScholarsBracers),
            16311 => Ok(Self::ScholarsPants),
            15748 => Ok(Self::ScholarsLoafers),
            13869 => Ok(Self::NinjaHatsuburi),
            13782 => Ok(Self::NinjaChainmail),
            13973 => Ok(Self::NinjaTekko),
            14226 => Ok(Self::NinjaHakama),
            14101 => Ok(Self::NinjaKyahan),

            18754 => Ok(Self::InfernoClaws),
            17859 => Ok(Self::Animator),
            17858 => Ok(Self::TurboAnimator),
            17857 => Ok(Self::AnimatorPlusOne),
            18731 => Ok(Self::AutomatonOil),
            18732 => Ok(Self::AutomatonOilPlusOne),
            18733 => Ok(Self::AutomatonOilPlusTwo),
            2333 => Ok(Self::PuppetmasterTestimony),
            40159 => Ok(Self::PuppetryTaj),
            40160 => Ok(Self::PuppetryTobe),
            40161 => Ok(Self::PuppetryDastanas),
            40162 => Ok(Self::PuppetryChuridars),
            40163 => Ok(Self::PuppetryBabouches),
            2238 => Ok(Self::Strobe),
            2239 => Ok(Self::TensionSpring),
            2240 => Ok(Self::Inhibitor),
            2241 => Ok(Self::TensionSpringII),
            2242 => Ok(Self::ManaBooster),
            2243 => Ok(Self::Loudspeaker),
            2244 => Ok(Self::Scanner),
            2245 => Ok(Self::LoudspeakerII),
            2246 => Ok(Self::Accelerator),
            2247 => Ok(Self::Scope),
            2248 => Ok(Self::PatternReader),
            2249 => Ok(Self::AcceleratorII),
            2250 => Ok(Self::ShockAbsorber),
            2251 => Ok(Self::ArmorPlate),
            2252 => Ok(Self::Analyzer),
            2253 => Ok(Self::ArmorPlateII),
            2254 => Ok(Self::Stabilizer),
            2255 => Ok(Self::VoltGun),
            2256 => Ok(Self::HeatSeeker),
            2257 => Ok(Self::StabilizerII),
            2258 => Ok(Self::ManaJammer),
            2259 => Ok(Self::Heatsink),
            2260 => Ok(Self::StealthScreen),
            2261 => Ok(Self::ManaJammerII),
            2262 => Ok(Self::AutoRepairKit),
            2263 => Ok(Self::Flashbulb),
            2264 => Ok(Self::DamageGauge),
            2265 => Ok(Self::AutoRepairKitII),
            2266 => Ok(Self::ManaTank),
            2267 => Ok(Self::ManaConverter),
            2268 => Ok(Self::ManaConserver),
            2269 => Ok(Self::ManaTankII),
            2322 => Ok(Self::Attuner),
            2323 => Ok(Self::TacticalProcessor),
            2324 => Ok(Self::DrumMagazine),
            2325 => Ok(Self::Equalizer),
            2326 => Ok(Self::TargetMarker),
            2327 => Ok(Self::ManaChanneler),
            2328 => Ok(Self::Eraser),
            2329 => Ok(Self::SmokeScreen),
            2347 => Ok(Self::ReactiveShield),
            2348 => Ok(Self::Tranquilizer),
            2349 => Ok(Self::TurboCharger),
            2350 => Ok(Self::Schurzen),
            2351 => Ok(Self::Dynamo),
            2352 => Ok(Self::Condenser),
            2353 => Ok(Self::OpticFiber),
            2354 => Ok(Self::Economizer),
            2409 => Ok(Self::FlameHolder),
            2410 => Ok(Self::IceMaker),
            2411 => Ok(Self::Replicator),
            2412 => Ok(Self::Hammermill),
            2413 => Ok(Self::Coiler),
            2414 => Ok(Self::SteamJacket),
            40153 => Ok(Self::KukulcanStaff),
            40154 => Ok(Self::EvokersHorn),
            40155 => Ok(Self::EvokersDoublet),
            40156 => Ok(Self::EvokersBracers),
            40157 => Ok(Self::EvokersSpats),
            40158 => Ok(Self::EvokersPigaches),
            1440 => Ok(Self::SummonerTestimony),
            1125 => Ok(Self::CarbuncleRuby),
            4896 => Ok(Self::FireSpiritPact),
            4897 => Ok(Self::IceSpiritPact),
            4898 => Ok(Self::AirSpiritPact),
            4899 => Ok(Self::EarthSpiritPact),
            4900 => Ok(Self::ThunderSpiritPact),
            4901 => Ok(Self::WaterSpiritPact),
            4902 => Ok(Self::LightSpiritPact),
            4903 => Ok(Self::DarkSpiritPact),
            40147 => Ok(Self::Peregrine),
            40148 => Ok(Self::DrachenArmet),
            40149 => Ok(Self::DrachenMail),
            40150 => Ok(Self::DrachenGloves),
            40151 => Ok(Self::DrachenBrais),
            40152 => Ok(Self::DrachenGreaves),
            1439 => Ok(Self::DragoonTestimony),
            18259 => Ok(Self::Angon),
            40141 => Ok(Self::BarbaroiAxe),
            40142 => Ok(Self::BeastHelm),
            40143 => Ok(Self::BeastJackcoat),
            40144 => Ok(Self::BeastGloves),
            40145 => Ok(Self::BeastTrousers),
            40146 => Ok(Self::BeastGaiters),
            1434 => Ok(Self::BeastmasterTestimony),
            17860 => Ok(Self::CarrotBroth),
            17861 => Ok(Self::FamousCarrotBroth),
            17864 => Ok(Self::HerbalBroth),
            17865 => Ok(Self::SingingHerbalBroth),
            17876 => Ok(Self::FishBroth),
            17877 => Ok(Self::FishOilBroth),
            17016 => Ok(Self::PetFoodAlpha),
            17017 => Ok(Self::PetFoodBeta),
            17018 => Ok(Self::PetFoodGamma),
            17019 => Ok(Self::PetFoodDelta),
            17020 => Ok(Self::PetFoodEpsilon),
            17021 => Ok(Self::PetFoodZeta),
            19251 => Ok(Self::PetRoborant),
            19252 => Ok(Self::PetPoultice),

            4668 => Ok(Self::BarfireScroll),
            4669 => Ok(Self::BarblizzardScroll),
            4670 => Ok(Self::BaraeroScroll),
            4671 => Ok(Self::BarstoneScroll),
            4672 => Ok(Self::BarthunderScroll),
            4673 => Ok(Self::BarwaterScroll),
            4674 => Ok(Self::BarfiraScroll),
            4675 => Ok(Self::BarblizzaraScroll),
            4676 => Ok(Self::BaraeraScroll),
            4677 => Ok(Self::BarstonraScroll),
            4678 => Ok(Self::BarthundraScroll),
            4679 => Ok(Self::BarwateraScroll),
            4680 => Ok(Self::BarsleepScroll),
            4681 => Ok(Self::BarpoisonScroll),
            4682 => Ok(Self::BarparalyzeScroll),
            4683 => Ok(Self::BarblindScroll),
            4684 => Ok(Self::BarsilenceScroll),
            4685 => Ok(Self::BarpetrifyScroll),
            4686 => Ok(Self::BarvirusScroll),
            4687 => Ok(Self::RecallJugnerScroll),
            4688 => Ok(Self::RecallPashhScroll),
            4689 => Ok(Self::RecallMeriphScroll),
            4694 => Ok(Self::BarsleepraScroll),
            4695 => Ok(Self::BarpoisonraScroll),
            4696 => Ok(Self::BarparalyzraScroll),
            4697 => Ok(Self::BarblindraScroll),
            4698 => Ok(Self::BarsilenceraScroll),
            4699 => Ok(Self::BarpetraScroll),
            4700 => Ok(Self::BarviraScroll),
            4704 => Ok(Self::AuspiceScroll),
            4714 => Ok(Self::PhalanxScroll),
            6571 => Ok(Self::PhalanxIIScroll),
            4728 => Ok(Self::TeleportYhoatScroll),
            4729 => Ok(Self::TeleportAltepScroll),
            4730 => Ok(Self::TeleportHollaScroll),
            4731 => Ok(Self::TeleportDemScroll),
            4732 => Ok(Self::TeleportMeaScroll),
            4733 => Ok(Self::ProtectraScroll),
            4734 => Ok(Self::ProtectraIIScroll),
            4735 => Ok(Self::ProtectraIIIScroll),
            4736 => Ok(Self::ProtectraIVScroll),
            4737 => Ok(Self::ProtectraVScroll),
            4738 => Ok(Self::ShellraScroll),
            4739 => Ok(Self::ShellraIIScroll),
            4740 => Ok(Self::ShellraIIIScroll),
            4741 => Ok(Self::ShellraIVScroll),
            4742 => Ok(Self::ShellraVScroll),
            4743 => Ok(Self::ReraiseScroll),
            4744 => Ok(Self::InvisibleScroll),
            4745 => Ok(Self::SneakScroll),
            4746 => Ok(Self::DeodorizeScroll),
            4747 => Ok(Self::TeleportVahzlScroll),
            4748 => Ok(Self::RaiseIIIScroll),
            4749 => Ok(Self::ReraiseIIScroll),
            4750 => Ok(Self::ReraiseIIIScroll),
            4812 => Ok(Self::FlareScroll),
            4813 => Ok(Self::FlareIIScroll),
            4814 => Ok(Self::FreezeScroll),
            4815 => Ok(Self::FreezeIIScroll),
            4816 => Ok(Self::TornadoScroll),
            4817 => Ok(Self::TornadoIIScroll),
            4818 => Ok(Self::QuakeScroll),
            4819 => Ok(Self::QuakeIIScroll),
            4820 => Ok(Self::BurstScroll),
            4821 => Ok(Self::BurstIIScroll),
            4822 => Ok(Self::FloodScroll),
            4823 => Ok(Self::FloodIIScroll),
            4840 => Ok(Self::BioIIIScroll),
            4843 => Ok(Self::BurnScroll),
            4844 => Ok(Self::FrostScroll),
            4845 => Ok(Self::ChokeScroll),
            4846 => Ok(Self::RaspScroll),
            4847 => Ok(Self::ShockScroll),
            4848 => Ok(Self::DrownScroll),
            4873 => Ok(Self::RetraceScroll),
            4857 => Ok(Self::BlazeSpikesScroll),
            4858 => Ok(Self::IceSpikesScroll),
            4859 => Ok(Self::ShockSpikesScroll),
            4869 => Ok(Self::WarpScroll),
            4870 => Ok(Self::WarpIIScroll),
            4871 => Ok(Self::EscapeScroll),
            4872 => Ok(Self::TractorScroll),
            4884 => Ok(Self::BlindIIScroll),

            4782 => Ok(Self::FiragaScroll),
            4783 => Ok(Self::FiragaIIScroll),
            4784 => Ok(Self::FiragaIIIScroll),
            4787 => Ok(Self::BlizzagaScroll),
            4788 => Ok(Self::BlizzagaIIScroll),
            4789 => Ok(Self::BlizzagaIIIScroll),
            4792 => Ok(Self::AerogaScroll),
            4793 => Ok(Self::AerogaIIScroll),
            4794 => Ok(Self::AerogaIIIScroll),
            4797 => Ok(Self::StonegaScroll),
            4798 => Ok(Self::StonegaIIScroll),
            4799 => Ok(Self::StonegaIIIScroll),
            4802 => Ok(Self::ThundagaScroll),
            4803 => Ok(Self::ThundagaIIScroll),
            4804 => Ok(Self::ThundagaIIIScroll),
            4807 => Ok(Self::WatergaScroll),
            4808 => Ok(Self::WatergaIIScroll),
            4809 => Ok(Self::WatergaIIIScroll),
            17152 => Ok(Self::Shortbow),
            17154 => Ok(Self::WrappedBow),
            17157 => Ok(Self::RapidBow),
            17160 => Ok(Self::Longbow),
            17162 => Ok(Self::GreatBow),
            17164 => Ok(Self::WarBow),
            17216 => Ok(Self::LightCrossbow),
            17218 => Ok(Self::Zamburak),
            17220 => Ok(Self::HeavyCrossbow),
            17257 => Ok(Self::BanditsGun),
            17274 => Ok(Self::DeluxeCarbine),
            17290 => Ok(Self::CoarseBoomerang),
            17280 => Ok(Self::Boomerang),
            17282 => Ok(Self::CombatCastersBoomerang),
            17286 => Ok(Self::RisingSun),
            17330 => Ok(Self::StoneArrow),
            17320 => Ok(Self::IronArrow),
            17321 => Ok(Self::SilverArrow),
            17339 => Ok(Self::BronzeBolt),
            17337 => Ok(Self::MythrilBolt),
            17338 => Ok(Self::DarksteelBolt),
            17340 => Ok(Self::Bullet),
            17312 => Ok(Self::IronBullet),
            17296 => Ok(Self::Pebble),
            17298 => Ok(Self::Tathlum),
            17299 => Ok(Self::Astragalos),
            17307 => Ok(Self::Dart),
            17310 => Ok(Self::Hyo),
            17311 => Ok(Self::DartPlus1),
            12290 => Ok(Self::MapleShield),
            12291 => Ok(Self::ElmShield),
            12292 => Ok(Self::MahoganyShield),
            12293 => Ok(Self::OakShield),
            12294 => Ok(Self::LeatherShield),
            12299 => Ok(Self::Aspis),
            12300 => Ok(Self::Targe),
            12301 => Ok(Self::Buckler),
            12311 => Ok(Self::Hoplon),

            16583 => Ok(Self::Claymore),
            16589 => Ok(Self::TwoHandedSword),
            16584 => Ok(Self::MythrilClaymore),
            16590 => Ok(Self::Greatsword),
            16585 => Ok(Self::DarksteelClaymore),
            16591 => Ok(Self::Zweihander),
            16640 => Ok(Self::BronzeAxe),
            16643 => Ok(Self::Battleaxe),
            16650 => Ok(Self::WarPick),
            16644 => Ok(Self::MythrilAxe),
            16645 => Ok(Self::DarksteelAxe),
            16652 => Ok(Self::DarksteelPick),
            16704 => Ok(Self::ButterflyAxe),
            16705 => Ok(Self::Greataxe),
            16706 => Ok(Self::HeavyAxe),
            18207 => Ok(Self::Kheten),
            16724 => Ok(Self::HeavyDarksteelAxe),
            16729 => Ok(Self::BerserkersAxe),
            16768 => Ok(Self::BronzeZaghnal),
            16769 => Ok(Self::BrassZaghnal),
            16770 => Ok(Self::Zaghnal),
            16796 => Ok(Self::MythrilZaghnal),
            18050 => Ok(Self::MandibularSickle),
            16832 => Ok(Self::Harpoon),
            16833 => Ok(Self::BronzeSpear),
            16834 => Ok(Self::BrassSpear),
            16835 => Ok(Self::Spear),
            16836 => Ok(Self::Halberd),
            16839 => Ok(Self::Partisan),
            16842 => Ok(Self::GoldenSpear),
            12449 => Ok(Self::BrassCap),
            12577 => Ok(Self::BrassHarness),
            12705 => Ok(Self::BrassMittens),
            12833 => Ok(Self::BrassSubligar),
            12961 => Ok(Self::BrassLeggings),
            12473 => Ok(Self::PoetsCirclet),
            12601 => Ok(Self::LinenRobe),
            12729 => Ok(Self::LinenCuffs),
            12857 => Ok(Self::LinenSlops),
            12985 => Ok(Self::HollyClogs),
            12455 => Ok(Self::BeetleMask),
            12583 => Ok(Self::BeetleHarness),
            12711 => Ok(Self::BeetleMittens),
            12835 => Ok(Self::BeetleSubligar),
            12967 => Ok(Self::BeetleLeggings),
            12474 => Ok(Self::WoolHat),
            12602 => Ok(Self::WoolRobe),
            12730 => Ok(Self::WoolCuffs),
            12858 => Ok(Self::WoolSlops),
            12986 => Ok(Self::ChestnutSabots),
            12450 => Ok(Self::PaddedCap),
            12578 => Ok(Self::PaddedArmor),
            12706 => Ok(Self::IronMittens),
            12836 => Ok(Self::IronSubligar),
            12962 => Ok(Self::Leggings),
            12442 => Ok(Self::StuddedBandana),
            12570 => Ok(Self::StuddedVest),
            12698 => Ok(Self::StuddedGloves),
            12826 => Ok(Self::StuddedTrousers),
            12954 => Ok(Self::StuddedBoots),
            12417 => Ok(Self::MythrilSallet),
            12545 => Ok(Self::MythrilBreastplate),
            12673 => Ok(Self::MythrilGauntlets),
            12801 => Ok(Self::MythrilCuisses),
            12929 => Ok(Self::MythrilLeggings),
            12467 => Ok(Self::WoolCap),
            12595 => Ok(Self::WoolGambison),
            12723 => Ok(Self::WoolBracers),
            12851 => Ok(Self::WoolHose),
            12979 => Ok(Self::WoolSocks),
            12476 => Ok(Self::SilkHat),
            12604 => Ok(Self::SilkCoat),
            12732 => Ok(Self::SilkCuffs),
            12860 => Ok(Self::SilkSlops),
            12988 => Ok(Self::Pigaches),
            12427 => Ok(Self::Bascinet),
            12596 => Ok(Self::BattleJupon),
            12852 => Ok(Self::BattleHose),
            13985 => Ok(Self::PlatinumBangles),
            14288 => Ok(Self::ClownsSubligar),
            11344 => Ok(Self::StyrneByrnie),
            11346 => Ok(Self::VelaJustaucorps),
            16407 => Ok(Self::BrassBaghnakhs),
            16412 => Ok(Self::MythrilClaws),
            16419 => Ok(Self::Patas),
            16420 => Ok(Self::BonePatas),
            16422 => Ok(Self::Tigerfangs),
            16450 => Ok(Self::Dagger),
            16468 => Ok(Self::DarksteelKnife),
            16469 => Ok(Self::CermetKnife),
            18006 => Ok(Self::HoplitesHarpe),
            16531 => Ok(Self::BrassXiphos),
            16537 => Ok(Self::MythrilSword),
            16567 => Ok(Self::KnightsSword),
            16539 => Ok(Self::CermetSword),
            16569 => Ok(Self::GoldSword),
            17026 => Ok(Self::BoneCudgel),
            17027 => Ok(Self::OakCudgel),
            17037 => Ok(Self::DarksteelMace),
            17096 => Ok(Self::HollyPole),
            17099 => Ok(Self::MahoganyPole),
            17100 => Ok(Self::EbonyPole),
            13440 => Ok(Self::AsceticsRing),
            13475 => Ok(Self::HermitsRing),
            13282 => Ok(Self::SaintlyRing),
            14760 => Ok(Self::CunningEarring),
            15836 => Ok(Self::SmilodonRing),
            14804 => Ok(Self::HarvestEarring),
            14805 => Ok(Self::HeimsEarring),
            14683 => Ok(Self::KshamaRingFour),
            14630 => Ok(Self::FlameRing),
            14632 => Ok(Self::AquaRing),
            14634 => Ok(Self::SoilRing),
            14636 => Ok(Self::BreezeRing),
            14638 => Ok(Self::ThunderRing),
            14640 => Ok(Self::SnowRing),
            4662 => Ok(Self::StoneskinScroll),
            4703 => Ok(Self::EsunaScroll),
            4702 => Ok(Self::SacrificeScroll),
            4751 => Ok(Self::EraseScroll),
            4646 => Ok(Self::BanishgaScroll),
            4647 => Ok(Self::BanishgaIIScroll),
            4721 => Ok(Self::ReposeScroll),
            4701 => Ok(Self::CuraScroll),
            4629 => Ok(Self::HolyScroll),
            4665 => Ok(Self::HasteScroll),
            4661 => Ok(Self::BlinkScroll),
            4663 => Ok(Self::AquaveilScroll),
            4860 => Ok(Self::StunScroll),
            4720 => Ok(Self::FlashScroll),
            4708 => Ok(Self::EnfireScroll),
            4709 => Ok(Self::EnblizzardScroll),
            4710 => Ok(Self::EnaeroScroll),
            4711 => Ok(Self::EnstoneScroll),
            4712 => Ok(Self::EnthunderScroll),
            4713 => Ok(Self::EnwaterScroll),
            4722 => Ok(Self::EnfireIIScroll),
            4723 => Ok(Self::EnblizzardIIScroll),
            4724 => Ok(Self::EnaeroIIScroll),
            4725 => Ok(Self::EnstoneIIScroll),
            4726 => Ok(Self::EnthunderIIScroll),
            4727 => Ok(Self::EnwaterIIScroll),
            4636 => Ok(Self::BanishScroll),
            4637 => Ok(Self::BanishIIScroll),
            4638 => Ok(Self::BanishIIIScroll),
            181 => Ok(Self::SanDorianFlag),
            129 => Ok(Self::ImperialStandard),
            15807 => Ok(Self::BalrahnsRing),
            15808 => Ok(Self::UlthalamsRing),
            15809 => Ok(Self::JalzahnsRing),
            16070 => Ok(Self::GloryCrown),
            1137 => Ok(Self::PrelateKey),
            1024 => Ok(Self::GhelsbaChestKey),
            1025 => Ok(Self::PalboroughChestKey),
            1026 => Ok(Self::GiddeusChestKey),
            1426 => Ok(Self::WarriorTestimony),
            1427 => Ok(Self::MonkTestimony),
            1428 => Ok(Self::WhiteMageTestimony),
            1429 => Ok(Self::BlackMageTestimony),
            1430 => Ok(Self::RedMageTestimony),
            1431 => Ok(Self::ThiefTestimony),
            1432 => Ok(Self::PaladinTestimony),
            4715 => Ok(Self::ReprisalScroll),
            1436 => Ok(Self::RangerTestimony),
            1437 => Ok(Self::SamuraiTestimony),
            40122 => Ok(Self::Magoroku),
            40123 => Ok(Self::MyochinKabuto),
            40124 => Ok(Self::MyochinDomaru),
            40125 => Ok(Self::MyochinKote),
            40126 => Ok(Self::MyochinHaidate),
            40127 => Ok(Self::MyochinSuneAte),
            40116 => Ok(Self::SnipingBow),
            40117 => Ok(Self::HuntersBeret),
            40118 => Ok(Self::HuntersJerkin),
            40119 => Ok(Self::HuntersBracers),
            40120 => Ok(Self::HuntersBraccae),
            40121 => Ok(Self::HuntersSocks),

            1433 => Ok(Self::DarkKnightTestimony),
            40110 => Ok(Self::RavenScythe),
            40111 => Ok(Self::ChaosBurgeonet),
            40112 => Ok(Self::ChaosCuirass),
            40113 => Ok(Self::ChaosGauntlets),
            40114 => Ok(Self::ChaosFlanchard),
            40115 => Ok(Self::ChaosSollerets),
            40130 => Ok(Self::AbsorbStrScroll),
            40131 => Ok(Self::AbsorbDexScroll),
            40132 => Ok(Self::AbsorbVitScroll),
            40133 => Ok(Self::AbsorbAgiScroll),
            40134 => Ok(Self::AbsorbIntScroll),
            40135 => Ok(Self::AbsorbMndScroll),
            40136 => Ok(Self::AbsorbChrScroll),
            40137 => Ok(Self::AbsorbTpScroll),
            40138 => Ok(Self::AbsorbAccuracyScroll),
            40139 => Ok(Self::DrainIIScroll),
            40140 => Ok(Self::DreadSpikesScroll),

            4181 => Ok(Self::InstantWarp),
            4961 => Ok(Self::TonkoIchiScroll),
            4946 => Ok(Self::UtsusemiIchiScroll),
            4928 => Ok(Self::KatonIchiScroll),
            4931 => Ok(Self::HyotonIchiScroll),
            4934 => Ok(Self::HutonIchiScroll),
            4937 => Ok(Self::DotonIchiScroll),
            4940 => Ok(Self::RaitonIchiScroll),
            4943 => Ok(Self::SuitonIchiScroll),
            4955 => Ok(Self::KurayamiIchiScroll),
            4952 => Ok(Self::HojoIchiScroll),
            4964 => Ok(Self::MonomiIchiScroll),
            4958 => Ok(Self::DokumoriIchiScroll),
            4949 => Ok(Self::JubakuIchiScroll),
            4962 => Ok(Self::TonkoNiScroll),
            4947 => Ok(Self::UtsusemiNiScroll),
            4929 => Ok(Self::KatonNiScroll),
            4932 => Ok(Self::HyotonNiScroll),
            4935 => Ok(Self::HutonNiScroll),
            4938 => Ok(Self::DotonNiScroll),
            4941 => Ok(Self::RaitonNiScroll),
            4944 => Ok(Self::SuitonNiScroll),
            4956 => Ok(Self::KurayamiNiScroll),
            4953 => Ok(Self::HojoNiScroll),
            4930 => Ok(Self::KatonSanScroll),
            4933 => Ok(Self::HyotonSanScroll),
            4936 => Ok(Self::HutonSanScroll),
            4939 => Ok(Self::DotonSanScroll),
            4942 => Ok(Self::RaitonSanScroll),
            4945 => Ok(Self::SuitonSanScroll),
            1161 => Ok(Self::Uchitake),
            1164 => Ok(Self::Tsurara),
            1167 => Ok(Self::KawahoriOgi),
            1170 => Ok(Self::Makibishi),
            1173 => Ok(Self::Hiraishin),
            1176 => Ok(Self::MizuDeppo),
            1179 => Ok(Self::Shihei),
            1182 => Ok(Self::Jusatsu),
            1185 => Ok(Self::Kaginawa),
            1188 => Ok(Self::SairuiRan),
            1191 => Ok(Self::Kodoku),
            1194 => Ok(Self::ShinobiTabi),
            2553 => Ok(Self::SanjakuTenugui),
            2176 => Ok(Self::FireCard),
            2177 => Ok(Self::IceCard),
            2178 => Ok(Self::WindCard),
            2179 => Ok(Self::EarthCard),
            2180 => Ok(Self::ThunderCard),
            2181 => Ok(Self::WaterCard),
            2182 => Ok(Self::LightCard),
            2183 => Ok(Self::DarkCard),
            4151 => Ok(Self::EchoDrops),
            4148 => Ok(Self::Antidote),
            4150 => Ok(Self::EyeDrops),
            4154 => Ok(Self::HolyWater),
            4622 => Ok(Self::PoisonaScroll),
            4624 => Ok(Self::BlindnaScroll),
            4623 => Ok(Self::ParalynaScroll),
            4625 => Ok(Self::SilenaScroll),
            4626 => Ok(Self::StonaScroll),
            4627 => Ok(Self::VirunaScroll),
            4628 => Ok(Self::CursnaScroll),
            4631 => Ok(Self::DiaScroll),
            4632 => Ok(Self::DiaIIScroll),
            4633 => Ok(Self::DiaIIIScroll),
            6569 => Ok(Self::SlowIIScroll),
            6570 => Ok(Self::ParalyzeIIScroll),
            4641 => Ok(Self::DiagaScroll),
            4664 => Ok(Self::SlowScroll),
            4666 => Ok(Self::ParalyzeScroll),
            4667 => Ok(Self::SilenceScroll),
            4824 => Ok(Self::GravityScroll),
            4828 => Ok(Self::PoisonScroll),
            4829 => Ok(Self::PoisonIIScroll),
            4838 => Ok(Self::BioScroll),
            4839 => Ok(Self::BioIIScroll),
            4853 => Ok(Self::DrainScroll),
            4855 => Ok(Self::AspirScroll),
            4861 => Ok(Self::SleepScroll),
            4862 => Ok(Self::BlindScroll),
            4866 => Ok(Self::BindScroll),
            4867 => Ok(Self::SleepIIScroll),
            4868 => Ok(Self::DispelScroll),
            4881 => Ok(Self::SleepgaScroll),
            4882 => Ok(Self::SleepgaIIScroll),
            4833 => Ok(Self::PoisongaScroll),

            4651 => Ok(Self::ProtectScroll),
            4652 => Ok(Self::ProtectIIScroll),
            4653 => Ok(Self::ProtectIIIScroll),
            4654 => Ok(Self::ProtectIVScroll),
            4656 => Ok(Self::ShellScroll),
            4657 => Ok(Self::ShellIIScroll),
            4658 => Ok(Self::ShellIIIScroll),
            4659 => Ok(Self::ShellIVScroll),
            4716 => Ok(Self::RegenScroll),
            4718 => Ok(Self::RegenIIScroll),
            4719 => Ok(Self::RegenIIIScroll),
            4717 => Ok(Self::RefreshScroll),
            4615 => Ok(Self::CuragaScroll),
            4616 => Ok(Self::CuragaIIScroll),
            4617 => Ok(Self::CuragaIIIScroll),
            4618 => Ok(Self::CuragaIVScroll),
            4620 => Ok(Self::RaiseScroll),
            4621 => Ok(Self::RaiseIIScroll),
            12289 => Ok(Self::LauanShield),
            12448 => Ok(Self::BronzeCap),
            12576 => Ok(Self::BronzeHarness),
            12704 => Ok(Self::BronzeMittens),
            12832 => Ok(Self::BronzeSubligar),
            12960 => Ok(Self::BronzeLeggings),
            12472 => Ok(Self::Circlet),
            12600 => Ok(Self::Robe),
            12728 => Ok(Self::Cuffs),
            12856 => Ok(Self::Slops),
            12984 => Ok(Self::AshClogs),
            12440 => Ok(Self::LeatherBandana),
            12568 => Ok(Self::LeatherVest),
            12696 => Ok(Self::LeatherGloves),
            12824 => Ok(Self::LeatherTrousers),
            12952 => Ok(Self::LeatherHighboots),
            13081 => Ok(Self::LeatherGorget),
            13075 => Ok(Self::FeatherCollar),
            13192 => Ok(Self::LeatherBelt),
            13204 => Ok(Self::HekoObi),
            13583 => Ok(Self::Cape),
            13594 => Ok(Self::RabbitMantle),
            1127 => Ok(Self::KindredSeal),
            1126 => Ok(Self::BeastmensSeal),
            1551 => Ok(Self::CloudyOrb),
            1552 => Ok(Self::SkyOrb),
            1131 => Ok(Self::StarOrb),
            1177 => Ok(Self::CometOrb),
            1130 => Ok(Self::MoonOrb),
            2955 => Ok(Self::KindredsCrest),
            2956 => Ok(Self::HighKindredsCrest),
            1088 => Ok(Self::AncientPapyrus),
            1089 => Ok(Self::ExorayMold),
            1090 => Ok(Self::BombCoal),
            884 => Ok(Self::BlackTigerFang),
            861 => Ok(Self::TigerHide),
            841 => Ok(Self::YagudoFeather),
            936 => Ok(Self::RockSalt),
            16392 => Ok(Self::MetalKnuckles),
            16399 => Ok(Self::Katars),
            16451 => Ok(Self::MythrilDagger),
            16467 => Ok(Self::MythrilKnife),
            16518 => Ok(Self::MythrilDegen),
            16566 => Ok(Self::Longsword),
            17025 => Ok(Self::ChestnutClub),
            17061 => Ok(Self::MythrilRod),
            17090 => Ok(Self::ElmStaff),
            17098 => Ok(Self::OakPole),

            4528 => Ok(Self::CrystalBass),
            597 => Ok(Self::MineGravel),
            599 => Ok(Self::MythrilSand),
            605 => Ok(Self::Pickaxe),
            12298 => Ok(Self::ParanaShield),
            537 => Ok(Self::DamselflyWorm),
            538 => Ok(Self::MagickedSkull),
            539 => Ok(Self::CrabApron),
            1 => Ok(Self::TrailToken),
            549 => Ok(Self::DelkfuttKey),
            4377 => Ok(Self::CoeurlMeat),
            495 => Ok(Self::QuadavCharm),
            494 => Ok(Self::QuadavAuguryShell),
            548 => Ok(Self::TenshodoInvite),
            2 => Ok(Self::TrainingSalve),
            3 => Ok(Self::TrainingBlade),
            4 => Ok(Self::HealingPrimer),
            5 => Ok(Self::ElementalPrimer),
            856 => Ok(Self::RabbitHide),
            928 => Ok(Self::BombAsh),
            891 => Ok(Self::BatFang),
            922 => Ok(Self::BatWing),
            847 => Ok(Self::BirdFeather),
            4374 => Ok(Self::Sleepshroom),
            846 => Ok(Self::InsectWing),
            852 => Ok(Self::LizardSkin),
            926 => Ok(Self::LizardTail),
            937 => Ok(Self::AnimalGlue),
            16656 => Ok(Self::OrcishAxe),
            1112 => Ok(Self::OrcishMailScales),
            4610 => Ok(Self::CureIIScroll),
            4611 => Ok(Self::CureIIIScroll),
            4612 => Ok(Self::CureIVScroll),
            4613 => Ok(Self::CureVScroll),
            4752 => Ok(Self::FireScroll),
            4753 => Ok(Self::FireIIScroll),
            4754 => Ok(Self::FireIIIScroll),
            4755 => Ok(Self::FireIVScroll),
            4757 => Ok(Self::BlizzardScroll),
            4758 => Ok(Self::BlizzardIIScroll),
            4759 => Ok(Self::BlizzardIIIScroll),
            4760 => Ok(Self::BlizzardIVScroll),
            4762 => Ok(Self::AeroScroll),
            4763 => Ok(Self::AeroIIScroll),
            4764 => Ok(Self::AeroIIIScroll),
            4765 => Ok(Self::AeroIVScroll),
            4768 => Ok(Self::StoneIIScroll),
            4769 => Ok(Self::StoneIIIScroll),
            4770 => Ok(Self::StoneIVScroll),
            4772 => Ok(Self::ThunderScroll),
            4773 => Ok(Self::ThunderIIScroll),
            4774 => Ok(Self::ThunderIIIScroll),
            4775 => Ok(Self::ThunderIVScroll),
            4777 => Ok(Self::WaterScroll),
            4778 => Ok(Self::WaterIIScroll),
            4779 => Ok(Self::WaterIIIScroll),
            4780 => Ok(Self::WaterIVScroll),
            4609 => Ok(Self::CureScroll),
            4767 => Ok(Self::StoneScroll),
            16385 => Ok(Self::Cesti),
            16465 => Ok(Self::BronzeKnife),
            16482 => Ok(Self::OnionDagger),
            16483 => Ok(Self::OnionKnife),
            958 => Ok(Self::Marguerite),
            1738 => Ok(Self::ShakudoIngot),
            1739 => Ok(Self::SquareOfBallonCloth),
            1740 => Ok(Self::Iolite),
            1741 => Ok(Self::HighQualityEftSkin),
            4529 => Ok(Self::Rolanberry881),
            4530 => Ok(Self::Rolanberry874),
            4531 => Ok(Self::Rolanberry864),
            535 => Ok(Self::EngravedKey),
            1729 => Ok(Self::MoblinHotrok),
            550 => Ok(Self::SteamClock),
            4526 => Ok(Self::SilkwormEgg),
            910 => Ok(Self::LumberingHorn),
            911 => Ok(Self::RampagingHorn),
            544 => Ok(Self::PileOfAnswerSheets),
            1017 => Ok(Self::ScorpionStinger),
            906 => Ok(Self::StarmiteShell),
            1696 => Ok(Self::MagickedSteel),
            1697 => Ok(Self::SpruceLumber),
            1698 => Ok(Self::ExtraFineFile),
            969 => Ok(Self::TenOfCups),
            13095 => Ok(Self::SandCharm),
            1667 => Ok(Self::ClusterCore),
            1653 => Ok(Self::DemonPen),
            1669 => Ok(Self::PinchOfHoaryBombAsh),
            2796 => Ok(Self::Tremorstone),
            489 => Ok(Self::BrokenLuShangsFishingRod),
            569 => Ok(Self::DishOfGusgenClay),
            2461 => Ok(Self::RustyMedal),
            2462 => Ok(Self::FrayedArrow),
            2463 => Ok(Self::TuftOfColorfulHair),
            2729 => Ok(Self::Hydrangea),
            1013 => Ok(Self::MorbolgerVine),
            16534 => Ok(Self::OnionSword),
            16535 => Ok(Self::BronzeSword),
            17068 => Ok(Self::OnionRod),
            17104 => Ok(Self::OnionStaff),
            17088 => Ok(Self::AshStaff),
            40000 => Ok(Self::FightersAxe),
            40001 => Ok(Self::FightersMask),
            40002 => Ok(Self::FightersLorica),
            40003 => Ok(Self::FightersMufflers),
            40004 => Ok(Self::FightersCuisses),
            40005 => Ok(Self::FightersCalligae),
            40006 => Ok(Self::TempleCesti),
            40007 => Ok(Self::TempleCrown),
            40008 => Ok(Self::TempleCyclas),
            40009 => Ok(Self::TempleGloves),
            40010 => Ok(Self::TempleHose),
            40011 => Ok(Self::TempleGaiters),
            40012 => Ok(Self::HealersHammer),
            40013 => Ok(Self::HealersCap),
            40014 => Ok(Self::HealersBriault),
            40015 => Ok(Self::HealersMitts),
            40016 => Ok(Self::HealersTights),
            40017 => Ok(Self::HealersDuckbills),
            40018 => Ok(Self::WizardsWand),
            40019 => Ok(Self::WizardsPetasos),
            40020 => Ok(Self::WizardsCoat),
            40021 => Ok(Self::WizardsGloves),
            40022 => Ok(Self::WizardsTonban),
            40023 => Ok(Self::WizardsSabots),
            40024 => Ok(Self::WarlocksSword),
            40025 => Ok(Self::WarlocksChapeau),
            40026 => Ok(Self::WarlocksTabard),
            40027 => Ok(Self::WarlocksGloves),
            40028 => Ok(Self::WarlocksTights),
            40029 => Ok(Self::WarlocksBoots),
            40030 => Ok(Self::RoguesKnife),
            40031 => Ok(Self::RoguesBonnet),
            40032 => Ok(Self::RoguesVest),
            40033 => Ok(Self::RoguesArmlets),
            40034 => Ok(Self::RoguesCulottes),
            40035 => Ok(Self::RoguesPoulaines),
            40036 => Ok(Self::AuthoredHasteGear),
            40037 => Ok(Self::AuthoredRefreshGear),
            40038 => Ok(Self::AuthoredRegainGear),
            40039 => Ok(Self::AuthoredEnmityGear),
            40040 => Ok(Self::AuthoredRangedAmmo),
            40041 => Ok(Self::AuthoredRangedWeapon),
            40042 => Ok(Self::GallantSword),
            40043 => Ok(Self::GallantCoronet),
            40044 => Ok(Self::GallantSurcoat),
            40045 => Ok(Self::GallantGauntlets),
            40046 => Ok(Self::GallantBreeches),
            40047 => Ok(Self::GallantLeggings),
            40048 => Ok(Self::FieldNeck20),
            40049 => Ok(Self::FieldNeck40),
            40050 => Ok(Self::FieldNeck60),
            40051 => Ok(Self::FieldNeck75),
            40052 => Ok(Self::FieldMantle20),
            40053 => Ok(Self::FieldMantle40),
            40054 => Ok(Self::FieldMantle60),
            40055 => Ok(Self::FieldMantle75),
            40056 => Ok(Self::FieldBelt20),
            40057 => Ok(Self::FieldBelt40),
            40058 => Ok(Self::FieldBelt60),
            40059 => Ok(Self::FieldBelt75),
            40060 => Ok(Self::FieldEarring1),
            40061 => Ok(Self::FieldEarring25),
            40062 => Ok(Self::FieldEarring50),
            40063 => Ok(Self::FieldEarring75),
            40064 => Ok(Self::FieldRing25),
            40065 => Ok(Self::FieldRing50),
            40066 => Ok(Self::FieldCap65),
            40067 => Ok(Self::FieldCoat65),
            40068 => Ok(Self::FieldGloves65),
            40069 => Ok(Self::FieldTrousers65),
            40070 => Ok(Self::FieldBoots65),
            40071 => Ok(Self::FieldCap75),
            40072 => Ok(Self::FieldCoat75),
            40073 => Ok(Self::FieldGloves75),
            40074 => Ok(Self::FieldTrousers75),
            40075 => Ok(Self::FieldBoots75),
            40076 => Ok(Self::TerminalCesti),
            40077 => Ok(Self::TerminalDagger),
            40078 => Ok(Self::TerminalSword),
            40079 => Ok(Self::TerminalGreatsword),
            40080 => Ok(Self::TerminalAxe),
            40081 => Ok(Self::TerminalGreatAxe),
            40082 => Ok(Self::TerminalScythe),
            40083 => Ok(Self::TerminalPolearm),
            40084 => Ok(Self::TerminalClub),
            40085 => Ok(Self::TerminalStaff),
            40086 => Ok(Self::TerminalBow),
            40087 => Ok(Self::TerminalCrossbow),
            40088 => Ok(Self::TerminalGun),
            40089 => Ok(Self::TerminalReturning),
            40090 => Ok(Self::TerminalThrown),
            40091 => Ok(Self::TerminalArrow),
            40092 => Ok(Self::TerminalBolt),
            40093 => Ok(Self::TerminalBullet),
            40094 => Ok(Self::TerminalShield),
            40100 => Ok(Self::InitiateKatana),
            40101 => Ok(Self::ScoutKatana),
            40102 => Ok(Self::AdeptKatana),
            40103 => Ok(Self::VeteranKatana),
            40104 => Ok(Self::MasterKatana),
            40105 => Ok(Self::InitiateGreatKatana),
            40106 => Ok(Self::ScoutGreatKatana),
            40107 => Ok(Self::AdeptGreatKatana),
            40108 => Ok(Self::VeteranGreatKatana),
            40109 => Ok(Self::MasterGreatKatana),
            4660 => Ok(Self::ShellVScroll),
            4690 => Ok(Self::BaramnesiaScroll),
            4691 => Ok(Self::BaramnesraScroll),
            4834 => Ok(Self::PoisongaIIScroll),
            4856 => Ok(Self::AspirIIScroll),
            5103 => Ok(Self::CrusadeScroll),
            5085 => Ok(Self::RegenIVScroll),
            4916 => Ok(Self::FiraScroll),
            4917 => Ok(Self::FiraIIScroll),
            4918 => Ok(Self::BlizzaraScroll),
            4919 => Ok(Self::BlizzaraIIScroll),
            4920 => Ok(Self::AeraScroll),
            4921 => Ok(Self::AeraIIScroll),
            4922 => Ok(Self::StoneraScroll),
            4923 => Ok(Self::StoneraIIScroll),
            4924 => Ok(Self::ThundaraScroll),
            4925 => Ok(Self::ThundaraIIScroll),
            4926 => Ok(Self::WateraScroll),
            4927 => Ok(Self::WateraIIScroll),
            4614 => Ok(Self::CureVIScroll),
            4619 => Ok(Self::CuragaVScroll),
            4630 => Ok(Self::HolyIIScroll),
            4655 => Ok(Self::ProtectVScroll),
            4756 => Ok(Self::FireVScroll),
            4761 => Ok(Self::BlizzardVScroll),
            4766 => Ok(Self::AeroVScroll),
            4771 => Ok(Self::StoneVScroll),
            4776 => Ok(Self::ThunderVScroll),
            4781 => Ok(Self::WaterVScroll),
            4850 => Ok(Self::RefreshIIScroll),
            5082 => Ok(Self::CuraIIScroll),
            5083 => Ok(Self::CuraIIIScroll),
            4890 => Ok(Self::FirajaScroll),
            4891 => Ok(Self::BlizzajaScroll),
            4892 => Ok(Self::AerojaScroll),
            4893 => Ok(Self::StonejaScroll),
            4894 => Ok(Self::ThundajaScroll),
            4895 => Ok(Self::WaterjaScroll),
            5086 => Ok(Self::RegenVScroll),
            27786 => Ok(Self::GeomancyGalero),
            27926 => Ok(Self::GeomancyTunic),
            28066 => Ok(Self::GeomancyMitaines),
            28206 => Ok(Self::GeomancyPants),
            28346 => Ok(Self::GeomancySandals),
            27787 => Ok(Self::RuneistBandeau),
            27927 => Ok(Self::RuneistCoat),
            28067 => Ok(Self::RuneistMitons),
            28207 => Ok(Self::RuneistTrousers),
            28347 => Ok(Self::RuneistBottes),
            26664 => Ok(Self::BaguaGalero),
            26840 => Ok(Self::BaguaTunic),
            27016 => Ok(Self::BaguaMitaines),
            27192 => Ok(Self::BaguaPants),
            27368 => Ok(Self::BaguaSandals),
            26666 => Ok(Self::FutharkBandeau),
            26842 => Ok(Self::FutharkCoat),
            27018 => Ok(Self::FutharkMitons),
            27194 => Ok(Self::FutharkTrousers),
            27370 => Ok(Self::FutharkBoots),
            26780 => Ok(Self::AzimuthHood),
            26938 => Ok(Self::AzimuthCoat),
            27092 => Ok(Self::AzimuthGloves),
            27277 => Ok(Self::AzimuthTights),
            27451 => Ok(Self::AzimuthGaiters),
            26782 => Ok(Self::ErilazGalea),
            26940 => Ok(Self::ErilazSurcoat),
            27094 => Ok(Self::ErilazGauntlets),
            27279 => Ok(Self::ErilazLegGuards),
            27453 => Ok(Self::ErilazGreaves),
            21460 => Ok(Self::MatreBell),
            21461 => Ok(Self::FiliaeBell),
            21462 => Ok(Self::EminentBell),
            21463 => Ok(Self::NepoteBell),
            21372 => Ok(Self::Dunna),
            20781 => Ok(Self::SowiloClaymore),
            2528 => Ok(Self::PlumeDor),
            2521 => Ok(Self::GnoleClaw),
            812 => Ok(Self::Deathstone),
            813 => Ok(Self::Angelstone),
            4145 => Ok(Self::Elixir),
            19214 => Ok(Self::FullmetalBullet),
            655 => Ok(Self::AdamanIngot),
            1711 => Ok(Self::MolybdenumIngot),
            747 => Ok(Self::OrichalcumIngot),
            2744 => Ok(Self::AngelSkinOrb),
            2705 => Ok(Self::SquareOfFoulard),
            2743 => Ok(Self::OxbloodOrb),
            956 => Ok(Self::Lilac),
            17010 => Ok(Self::GoliathWorm),
            4213 => Ok(Self::IcarusWing),
            18612 => Ok(Self::RamStaff),
            15970 => Ok(Self::StoicEarring),
            15775 => Ok(Self::UnfetteredRing),
            15521 => Ok(Self::TemperedChain),
            15884 => Ok(Self::PotentBelt),
            15490 => Ok(Self::MiraculousCape),
            14933 => Ok(Self::AmirKolluks),
            16069 => Ok(Self::PahluwanQalansuwa),
            15606 => Ok(Self::YigitSeraweels),
            15971 => Ok(Self::AntivenomEarring),
            15776 => Ok(Self::EbullientRing),
            15522 => Ok(Self::EnlightenedChain),
            15885 => Ok(Self::SpectralBelt),
            15491 => Ok(Self::BullseyeCape),
            14935 => Ok(Self::YigitGages),
            15688 => Ok(Self::AmirBoots),
            15609 => Ok(Self::PahluwanSeraweels),
            15972 => Ok(Self::InsomniaEarring),
            15777 => Ok(Self::HaleRing),
            15523 => Ok(Self::ChivalrousChain),
            15886 => Ok(Self::PreciseBelt),
            15492 => Ok(Self::IntensifyingCape),
            14940 => Ok(Self::PahluwanDastanas),
            15690 => Ok(Self::YigitCrackows),
            14525 => Ok(Self::AmirKorazin),
            15973 => Ok(Self::VisionEarring),
            15778 => Ok(Self::UnyieldingRing),
            15524 => Ok(Self::FortifiedChain),
            15887 => Ok(Self::ResoluteBelt),
            15493 => Ok(Self::BushidoCape),
            16062 => Ok(Self::AmirPuggaree),
            15695 => Ok(Self::PahluwanCrackows),
            14527 => Ok(Self::YigitGomlek),
            15974 => Ok(Self::VelocityEarring),
            15779 => Ok(Self::GarrulousRing),
            15525 => Ok(Self::GrandioseChain),
            15888 => Ok(Self::HurlingBelt),
            15494 => Ok(Self::InvigoratingCape),
            16064 => Ok(Self::YigitTurban),
            15604 => Ok(Self::AmirDirs),
            14530 => Ok(Self::PahluwanKhazagand),
            17167 => Ok(Self::RoyalArchersLongbow),
            16544 => Ok(Self::RoyalArchersSword),
            12510 => Ok(Self::RoyalFootmansBandana),
            12753 => Ok(Self::RoyalFootmansGloves),
            13004 => Ok(Self::RoyalFootmansBoots),
            16691 => Ok(Self::RoyalArchersCesti),
            13718 => Ok(Self::RoyalFootmansTunic),
            16852 => Ok(Self::RoyalSpearmansSpear),
            12630 => Ok(Self::RoyalFootmansVest),
            12882 => Ok(Self::RoyalFootmansTrousers),
            17367 => Ok(Self::RoyalSpearmansHorn),
            13045 => Ok(Self::RoyalFootmansClogs),
            16844 => Ok(Self::RoyalSquiresHalberd),
            12431 => Ok(Self::RoyalSquiresHelm),
            12687 => Ok(Self::RoyalSquiresMufflers),
            12943 => Ok(Self::RoyalSquiresSollerets),
            16744 => Ok(Self::RoyalSquiresDagger),
            17150 => Ok(Self::RoyalSquiresMace),
            16601 => Ok(Self::RoyalSwordsmansBlade),
            12559 => Ok(Self::RoyalSquiresChainmail),
            12815 => Ok(Self::RoyalSquiresBreeches),
            13719 => Ok(Self::RoyalSquiresRobe),
            16851 => Ok(Self::RoyalKnightArmyLance),
            16571 => Ok(Self::TempleKnightArmySword),
            12686 => Ok(Self::RoyalKnightsMufflers),
            12942 => Ok(Self::RoyalKnightsSollerets),
            13220 => Ok(Self::RoyalKnightsBelt),
            13720 => Ok(Self::RoyalKnightsCloak),
            16433 => Ok(Self::LegionnairesKnuckles),
            17223 => Ok(Self::LegionnairesCrossbow),
            16648 => Ok(Self::LegionnairesAxe),
            12509 => Ok(Self::LegionnairesCap),
            12752 => Ok(Self::LegionnairesMittens),
            13003 => Ok(Self::LegionnairesLeggings),
            17128 => Ok(Self::LegionnairesStaff),
            16780 => Ok(Self::LegionnairesScythe),
            17048 => Ok(Self::DecurionsHammer),
            12629 => Ok(Self::LegionnairesHarness),
            12881 => Ok(Self::LegionnairesSubligar),
            16745 => Ok(Self::DecurionsDagger),
            16712 => Ok(Self::CenturionsAxe),
            12438 => Ok(Self::CenturionsVisor),
            12566 => Ok(Self::CenturionsScaleMail),
            12694 => Ok(Self::CenturionsFingerGauntlets),
            12822 => Ok(Self::CenturionsCuisses),
            12950 => Ok(Self::CenturionsGreaves),
            16806 => Ok(Self::CenturionsSword),
            13830 => Ok(Self::LegionnairesCirclet),
            16516 => Ok(Self::JuniorMusketeersTuck),
            12422 => Ok(Self::IronMusketeersArmet),
            12678 => Ok(Self::IronMusketeersGauntlets),
            12934 => Ok(Self::IronMusketeersSabatons),
            13721 => Ok(Self::IronMusketeersGambison),
            17283 => Ok(Self::JuniorMusketeersChakram),
            16529 => Ok(Self::MusketeersSword),
            12550 => Ok(Self::IronMusketeersCuirass),
            12806 => Ok(Self::IronMusketeersCuisses),
            17129 => Ok(Self::MusketeersPole),
            17253 => Ok(Self::MusketeerGun),
            17159 => Ok(Self::FreeswordsBow),
            17028 => Ok(Self::FreeswordsClub),
            16442 => Ok(Self::FreeswordsBaghnakhs),
            12915 => Ok(Self::FreeswordsSlops),
            17130 => Ok(Self::FreeswordsStaff),
            17103 => Ok(Self::MercenarysPole),
            12484 => Ok(Self::MercenarysHachimaki),
            12653 => Ok(Self::MercenarysGi),
            12719 => Ok(Self::MercenarysTekko),
            12855 => Ok(Self::MercenarysSitabaki),
            12975 => Ok(Self::MercenarysKyahan),
            16746 => Ok(Self::MercenarysKnife),
            16930 => Ok(Self::MercenarysGreatsword),
            16776 => Ok(Self::MercenaryCaptainsScythe),
            12470 => Ok(Self::MercenaryCaptainsHeadgear),
            12598 => Ok(Self::MercenaryCaptainsDoublet),
            12726 => Ok(Self::MercenaryCaptainsGloves),
            12854 => Ok(Self::MercenaryCaptainsHose),
            12982 => Ok(Self::MercenaryCaptainsGaiters),
            16747 => Ok(Self::MercenaryCaptainsKukri),
            16463 => Ok(Self::CombatCastersDagger),
            12614 => Ok(Self::CombatCastersCloak),
            12743 => Ok(Self::CombatCastersMitts),
            12870 => Ok(Self::CombatCastersSlacks),
            12998 => Ok(Self::CombatCastersShoes),
            16807 => Ok(Self::CombatCastersScimitar),
            16669 => Ok(Self::CombatCastersAxe),
            17082 => Ok(Self::TacticianMagiciansWand),
            12478 => Ok(Self::TacticianMagiciansHat),
            12606 => Ok(Self::TacticianMagiciansCoat),
            12734 => Ok(Self::TacticianMagiciansCuffs),
            12862 => Ok(Self::TacticianMagiciansSlops),
            12990 => Ok(Self::TacticianMagiciansPigaches),
            16810 => Ok(Self::TacticianMagiciansEspadon),
            16694 => Ok(Self::TacticianMagiciansHooks),
            18408 => Ok(Self::YigitBulawa),
            18485 => Ok(Self::ImperialBhuj),
            18365 => Ok(Self::PahluwanPatas),
            17715 => Ok(Self::StormTulwar),
            18113 => Ok(Self::ImperialNeza),
            17951 => Ok(Self::StormTabar),
            18583 => Ok(Self::ImperialPole),
            18388 => Ok(Self::Doombringer),
            18417 => Ok(Self::Sayosamonji),
            18025 => Ok(Self::Khanjar),
            18435 => Ok(Self::Hotarumaru),
            18686 => Ok(Self::ImperialGun),
            18685 => Ok(Self::ImperialKaman),
            18065 => Ok(Self::StormZaghnal),
            17851 => Ok(Self::StormFife),
            18492 => Ok(Self::SturdyAxe),
            18753 => Ok(Self::BurningFists),
            18851 => Ok(Self::Werebuster),
            18589 => Ok(Self::MagesStaff),
            17742 => Ok(Self::VorpalSword),
            18003 => Ok(Self::Swordbreaker),
            17744 => Ok(Self::BraveBlade),
            18944 => Ok(Self::DeathSickle),
            17956 => Ok(Self::DoubleAxe),
            18034 => Ok(Self::DancingDagger),
            18719 => Ok(Self::KillerBow),
            18443 => Ok(Self::Windslicer),
            18426 => Ok(Self::SasukeKatana),
            18120 => Ok(Self::RadiantLance),
            18590 => Ok(Self::ScepterStaff),
            17743 => Ok(Self::Wightslayer),
            18720 => Ok(Self::Quicksilver),
            19102 => Ok(Self::MainGauche),
            18592 => Ok(Self::ElderStaff),
            16276 => Ok(Self::RepublicanSilverMedal),
            15929 => Ok(Self::GoblinBelt),
            5770 => Ok(Self::SuperReraiser),
            18613 => Ok(Self::FourthStaff),
            5704 => Ok(Self::AnglersCassoulet),
            4174 => Ok(Self::VileElixir),
            4175 => Ok(Self::VileElixirPlusOne),
            184 => Ok(Self::JeunoanFlag),
            15754 => Ok(Self::SprintersShoes),
            12631 => Ok(Self::HumeTunic),
            12632 => Ok(Self::HumeVest),
            12633 => Ok(Self::ElvaanJerkin),
            12634 => Ok(Self::ElvaanBodice),
            12635 => Ok(Self::TarutaruKaftan),
            12636 => Ok(Self::MithranSeparates),
            12637 => Ok(Self::GalkanSurcoat),
            12754 => Ok(Self::HumeMGloves),
            12755 => Ok(Self::ElvaanGloves),
            12756 => Ok(Self::TarutaruMitts),
            12757 => Ok(Self::MithranGauntlets),
            12758 => Ok(Self::GalkanBracers),
            12759 => Ok(Self::ElvaanGauntlets),
            12760 => Ok(Self::HumeFGloves),
            12883 => Ok(Self::HumeSlacks),
            12884 => Ok(Self::HumePants),
            12885 => Ok(Self::ElvaanMChausses),
            12886 => Ok(Self::TarutaruBraccae),
            12887 => Ok(Self::MithranLoincloth),
            12888 => Ok(Self::GalkanBraguette),
            12889 => Ok(Self::ElvaanFChausses),
            13005 => Ok(Self::HumeMBoots),
            13006 => Ok(Self::ElvaanMLedelsens),
            13007 => Ok(Self::TarutaruClomps),
            13008 => Ok(Self::MithranGaiters),
            13009 => Ok(Self::GalkanSandals),
            13010 => Ok(Self::HumeFBoots),
            13011 => Ok(Self::ElvaanFLedelsens),
            13184 => Ok(Self::WhiteBelt),
            13495 => Ok(Self::SanDorianRing),
            13496 => Ok(Self::WindurstianRing),
            13497 => Ok(Self::BastokanRing),
            4144 => Ok(Self::HiElixir),
            139 => Ok(Self::StarGlobe),
            17384 => Ok(Self::CarbonFishingRod),
            182 => Ok(Self::BastokanFlag),
            183 => Ok(Self::WindurstianFlag),
            13134 => Ok(Self::AshuraNecklace),
            2184 => Ok(Self::ImperialBronzePiece),
            2185 => Ok(Self::ImperialSilverPiece),
            2186 => Ok(Self::ImperialMythrilPiece),
            2187 => Ok(Self::ImperialGoldPiece),
            14657 => Ok(Self::DucalGuardsRing),
            14672 => Ok(Self::TavnazianRing),
            15543 => Ok(Self::RajasRing),
            15544 => Ok(Self::SattvaRing),
            15545 => Ok(Self::TamasRing),
            15962 => Ok(Self::StaticEarring),
            15963 => Ok(Self::MagneticEarring),
            15964 => Ok(Self::HollowEarring),
            15965 => Ok(Self::EtherealEarring),
            1021 => Ok(Self::Hatchet),
            883 => Ok(Self::BehemothHorn),
            10157 => Ok(Self::CipherSemih),
            10158 => Ok(Self::CipherHalver),
            10159 => Ok(Self::CipherLionII),
            10160 => Ok(Self::CipherZeidII),
            10167 => Ok(Self::CipherTenzenII),
            10168 => Ok(Self::CipherPrisheII),
            10169 => Ok(Self::CipherAbquhbah),
            10170 => Ok(Self::CipherNashmeiraII),
            10171 => Ok(Self::CipherLilisetteII),
            10139 => Ok(Self::CipherRahal),
            10146 => Ok(Self::CipherKukki),
            10180 => Ok(Self::CipherMakki),
            10121 => Ok(Self::CipherOvjang),
            10122 => Ok(Self::CipherMnejing),
            // Rhapsodies of Vana'diel's Set Free items.
            9082 => Ok(Self::BeePollen),
            9083 => Ok(Self::MandraDewdrop),

            // re817: the field drop items and the crystals.
            _ => drop_items::decode(id).ok_or_else(|| "Unknown inventory item.".into()),
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            Self::FoeRequiemScroll => "Scroll of Foe Requiem",
            Self::FoeRequiemIIScroll => "Scroll of Foe Requiem II",
            Self::FoeRequiemIIIScroll => "Scroll of Foe Requiem III",
            Self::FoeRequiemIVScroll => "Scroll of Foe Requiem IV",
            Self::FoeRequiemVScroll => "Scroll of Foe Requiem V",
            Self::FoeRequiemVIScroll => "Scroll of Foe Requiem VI",
            Self::HordeLullabyScroll => "Scroll of Horde Lullaby",
            Self::ArmysPaeonScroll => "Scroll of Army's Paeon",
            Self::ArmysPaeonIIScroll => "Scroll of Army's Paeon II",
            Self::ArmysPaeonIIIScroll => "Scroll of Army's Paeon III",
            Self::ArmysPaeonIVScroll => "Scroll of Army's Paeon IV",
            Self::ArmysPaeonVScroll => "Scroll of Army's Paeon V",
            Self::MagesBalladScroll => "Scroll of Mage's Ballad",
            Self::MagesBalladIIScroll => "Scroll of Mage's Ballad II",
            Self::KnightsMinneScroll => "Scroll of Knight's Minne",
            Self::KnightsMinneIIScroll => "Scroll of Knight's Minne II",
            Self::KnightsMinneIIIScroll => "Scroll of Knight's Minne III",
            Self::KnightsMinneIVScroll => "Scroll of Knight's Minne IV",
            Self::ValorMinuetScroll => "Scroll of Valor Minuet",
            Self::ValorMinuetIIScroll => "Scroll of Valor Minuet II",
            Self::ValorMinuetIIIScroll => "Scroll of Valor Minuet III",
            Self::ValorMinuetIVScroll => "Scroll of Valor Minuet IV",
            Self::SwordMadrigalScroll => "Scroll of Sword Madrigal",
            Self::BladeMadrigalScroll => "Scroll of Blade Madrigal",
            Self::HuntersPreludeScroll => "Scroll of Hunter's Prelude",
            Self::ArchersPreludeScroll => "Scroll of Archer's Prelude",
            Self::SheepfoeMamboScroll => "Scroll of Sheepfoe Mambo",
            Self::DragonfoeMamboScroll => "Scroll of Dragonfoe Mambo",
            Self::FowlAubadeScroll => "Scroll of Fowl Aubade",
            Self::HerbPastoralScroll => "Scroll of Herb Pastoral",
            Self::ShiningFantasiaScroll => "Scroll of Shining Fantasia",
            Self::ScopsOperettaScroll => "Scroll of Scop's Operetta",
            Self::PuppetsOperettaScroll => "Scroll of Puppet's Operetta",
            Self::GoldCapriccioScroll => "Scroll of Gold Capriccio",
            Self::WardingRoundScroll => "Scroll of Warding Round",
            Self::GoblinGavotteScroll => "Scroll of Goblin Gavotte",
            Self::AdvancingMarchScroll => "Scroll of Advancing March",
            Self::VictoryMarchScroll => "Scroll of Victory March",
            Self::BattlefieldElegyScroll => "Scroll of Battlefield Elegy",
            Self::CarnageElegyScroll => "Scroll of Carnage Elegy",
            Self::SinewyEtudeScroll => "Scroll of Sinewy Etude",
            Self::DextrousEtudeScroll => "Scroll of Dextrous Etude",
            Self::VivaciousEtudeScroll => "Scroll of Vivacious Etude",
            Self::QuickEtudeScroll => "Scroll of Quick Etude",
            Self::LearnedEtudeScroll => "Scroll of Learned Etude",
            Self::SpiritedEtudeScroll => "Scroll of Spirited Etude",
            Self::EnchantingEtudeScroll => "Scroll of Enchanting Etude",
            Self::HerculeanEtudeScroll => "Scroll of Herculean Etude",
            Self::UncannyEtudeScroll => "Scroll of Uncanny Etude",
            Self::VitalEtudeScroll => "Scroll of Vital Etude",
            Self::SwiftEtudeScroll => "Scroll of Swift Etude",
            Self::SageEtudeScroll => "Scroll of Sage Etude",
            Self::LogicalEtudeScroll => "Scroll of Logical Etude",
            Self::BewitchingEtudeScroll => "Scroll of Bewitching Etude",
            Self::FireCarolScroll => "Scroll of Fire Carol",
            Self::IceCarolScroll => "Scroll of Ice Carol",
            Self::WindCarolScroll => "Scroll of Wind Carol",
            Self::EarthCarolScroll => "Scroll of Earth Carol",
            Self::LightningCarolScroll => "Scroll of Lightning Carol",
            Self::WaterCarolScroll => "Scroll of Water Carol",
            Self::LightCarolScroll => "Scroll of Light Carol",
            Self::DarkCarolScroll => "Scroll of Dark Carol",
            Self::FireThrenodyScroll => "Scroll of Fire Threnody",
            Self::IceThrenodyScroll => "Scroll of Ice Threnody",
            Self::WindThrenodyScroll => "Scroll of Wind Threnody",
            Self::EarthThrenodyScroll => "Scroll of Earth Threnody",
            Self::LtngThrenodyScroll => "Scroll of Ltng. Threnody",
            Self::WaterThrenodyScroll => "Scroll of Water Threnody",
            Self::LightThrenodyScroll => "Scroll of Light Threnody",
            Self::DarkThrenodyScroll => "Scroll of Dark Threnody",
            Self::MagicFinaleScroll => "Scroll of Magic Finale",
            Self::FoeLullabyScroll => "Scroll of Foe Lullaby",
            Self::GoddessHymnusScroll => "Scroll of Goddess's Hymnus",
            Self::ChocoboMazurkaScroll => "Scroll of Chocobo Mazurka",
            Self::MaidensVirelaiScroll => "Scroll of Maiden's Virelai",
            Self::RaptorMazurkaScroll => "Scroll of Raptor Mazurka",
            Self::Flute => "Flute",
            Self::Cornette => "Cornette",
            Self::Piccolo => "Piccolo",
            Self::Gemshorn => "Gemshorn",
            Self::SirenFlute => "Siren Flute",
            Self::Traversiere => "Traversiere",
            Self::Horn => "Horn",
            Self::AngelsFlute => "Angel's Flute",
            Self::Crumhorn => "Crumhorn",
            Self::Shofar => "Shofar",
            Self::MapleHarp => "Maple Harp",
            Self::Harp => "Harp",
            Self::RoseHarp => "Rose Harp",
            Self::LamiaHarp => "Lamia Harp",
            Self::EbonyHarp => "Ebony Harp",
            Self::MythicHarp => "Mythic Harp",
            Self::CytharaAnglica => "Cythara Anglica",
            Self::PaperKnife => "Paper Knife",
            Self::ChoralRoundlet => "Choral Roundlet",
            Self::ChoralJstcorps => "Choral Jstcorps",
            Self::ChoralCuffs => "Choral Cuffs",
            Self::ChoralCannions => "Choral Cannions",
            Self::ChoralSlippers => "Choral Slippers",
            Self::BardTestimony => "Bard's Testimony",
            Self::NinjaTestimony => "Ninja's Testimony",
            Self::BlueMageTestimony => "Blue Mage's Testimony",
            Self::CorsairTestimony => "Corsair's Testimony",
            Self::DancerTestimony => "Dancer's Testimony",
            Self::ScholarTestimony => "Scholar's Testimony",
            Self::ImmortalsScimitar => "Immortal's Scimitar",
            Self::MagusKeffiyeh => "Magus Keffiyeh",
            Self::MagusJubbah => "Magus Jubbah",
            Self::MagusBazubands => "Magus Bazubands",
            Self::MagusShalwar => "Magus Shalwar",
            Self::MagusCharuqs => "Magus Charuqs",
            Self::Yoshimitsu => "Yoshimitsu",
            Self::TrumpGun => "Trump Gun",
            Self::CorsairsTricorne => "Corsair's Tricorne",
            Self::CorsairsFrac => "Corsair's Frac",
            Self::CorsairsGants => "Corsair's Gants",
            Self::CorsairsCulottes => "Corsair's Culottes",
            Self::CorsairsBottes => "Corsair's Bottes",
            Self::WarHoop => "War Hoop",
            Self::DancersTiara => "Dancer's Tiara",
            Self::DancersCasaque => "Dancer's Casaque",
            Self::DancersBangles => "Dancer's Bangles",
            Self::DancersTights => "Dancer's Tights",
            Self::DancersToeShoes => "Dancer's Shoes",
            Self::ScholarsMortarboard => "Scholar's M.board",
            Self::ScholarsGown => "Scholar's Gown",
            Self::ScholarsBracers => "Scholar's Bracers",
            Self::ScholarsPants => "Scholar's Pants",
            Self::ScholarsLoafers => "Scholar's Loafers",
            Self::NinjaHatsuburi => "Ninja Hatsuburi",
            Self::NinjaChainmail => "Ninja Chainmail",
            Self::NinjaTekko => "Ninja Tekko",
            Self::NinjaHakama => "Ninja Hakama",
            Self::NinjaKyahan => "Ninja Kyahan",

            Self::KukulcanStaff => "Kukulcan's Staff",
            Self::EvokersHorn => "Evoker's Horn",
            Self::EvokersDoublet => "Evoker's Doublet",
            Self::EvokersBracers => "Evoker's Bracers",
            Self::EvokersSpats => "Evoker's Spats",
            Self::EvokersPigaches => "Evoker's Pigaches",
            Self::InfernoClaws => "Inferno Claws",
            Self::Animator => "Animator",
            Self::TurboAnimator => "Turbo Animator",
            Self::AnimatorPlusOne => "Animator +1",
            Self::AutomatonOil => "Automaton Oil",
            Self::AutomatonOilPlusOne => "Automaton Oil +1",
            Self::AutomatonOilPlusTwo => "Automaton Oil +2",
            Self::PuppetmasterTestimony => "Puppetmaster's Testimony",
            Self::PuppetryTaj => "Puppetry Taj",
            Self::PuppetryTobe => "Puppetry Tobe",
            Self::PuppetryDastanas => "Puppetry Dastanas",
            Self::PuppetryChuridars => "Puppetry Churidars",
            Self::PuppetryBabouches => "Puppetry Babouches",
            Self::Strobe => "Strobe",
            Self::TensionSpring => "Tension Spring",
            Self::Inhibitor => "Inhibitor",
            Self::TensionSpringII => "Tension Spring II",
            Self::ManaBooster => "Mana Booster",
            Self::Loudspeaker => "Loudspeaker",
            Self::Scanner => "Scanner",
            Self::LoudspeakerII => "Loudspeaker II",
            Self::Accelerator => "Accelerator",
            Self::Scope => "Scope",
            Self::PatternReader => "Pattern Reader",
            Self::AcceleratorII => "Accelerator II",
            Self::ShockAbsorber => "Shock Absorber",
            Self::ArmorPlate => "Armor Plate",
            Self::Analyzer => "Analyzer",
            Self::ArmorPlateII => "Armor Plate II",
            Self::Stabilizer => "Stabilizer",
            Self::VoltGun => "Volt Gun",
            Self::HeatSeeker => "Heat Seeker",
            Self::StabilizerII => "Stabilizer II",
            Self::ManaJammer => "Mana Jammer",
            Self::Heatsink => "Heatsink",
            Self::StealthScreen => "Stealth Screen",
            Self::ManaJammerII => "Mana Jammer II",
            Self::AutoRepairKit => "Auto-Repair Kit",
            Self::Flashbulb => "Flashbulb",
            Self::DamageGauge => "Damage Gauge",
            Self::AutoRepairKitII => "Auto-Repair Kit II",
            Self::ManaTank => "Mana Tank",
            Self::ManaConverter => "Mana Converter",
            Self::ManaConserver => "Mana Conserver",
            Self::ManaTankII => "Mana Tank II",
            Self::Attuner => "Attuner",
            Self::TacticalProcessor => "Tactical Processor",
            Self::DrumMagazine => "Drum Magazine",
            Self::Equalizer => "Equalizer",
            Self::TargetMarker => "Target Marker",
            Self::ManaChanneler => "Mana Channeler",
            Self::Eraser => "Eraser",
            Self::SmokeScreen => "Smoke Screen",
            Self::ReactiveShield => "Reactive Shield",
            Self::Tranquilizer => "Tranquilizer",
            Self::TurboCharger => "Turbo Charger",
            Self::Schurzen => "Schurzen",
            Self::Dynamo => "Dynamo",
            Self::Condenser => "Condenser",
            Self::OpticFiber => "Optic Fiber",
            Self::Economizer => "Economizer",
            Self::FlameHolder => "Flame Holder",
            Self::IceMaker => "Ice Maker",
            Self::Replicator => "Replicator",
            Self::Hammermill => "Hammermill",
            Self::Coiler => "Coiler",
            Self::SteamJacket => "Steam Jacket",
            Self::SummonerTestimony => "Summoner's Testimony",
            Self::CarbuncleRuby => "Carbuncle's Ruby",
            Self::FireSpiritPact => "Fire Spirit pact",
            Self::IceSpiritPact => "Ice Spirit pact",
            Self::AirSpiritPact => "Air Spirit pact",
            Self::EarthSpiritPact => "Earth Spirit pact",
            Self::ThunderSpiritPact => "Thunder Spirit pact",
            Self::WaterSpiritPact => "Water Spirit pact",
            Self::LightSpiritPact => "Light Spirit pact",
            Self::DarkSpiritPact => "Dark Spirit pact",
            Self::Peregrine => "Peregrine",
            Self::DrachenArmet => "Drachen Armet",
            Self::DrachenMail => "Drachen Mail",
            Self::DrachenGloves => "Drachen Finger Gauntlets",
            Self::DrachenBrais => "Drachen Brais",
            Self::DrachenGreaves => "Drachen Greaves",
            Self::DragoonTestimony => "Dragoon's Testimony",
            Self::Angon => "Angon",
            Self::BarbaroiAxe => "Barbaroi Axe",
            Self::BeastHelm => "Beast Helm",
            Self::BeastJackcoat => "Beast Jackcoat",
            Self::BeastGloves => "Beast Gloves",
            Self::BeastTrousers => "Beast Trousers",
            Self::BeastGaiters => "Beast Gaiters",
            Self::BeastmasterTestimony => "Beastmaster's Testimony",
            Self::CarrotBroth => "Carrot Broth",
            Self::FamousCarrotBroth => "Famous Carrot Broth",
            Self::HerbalBroth => "Herbal Broth",
            Self::SingingHerbalBroth => "Singing Herbal Broth",
            Self::FishBroth => "Fish Broth",
            Self::FishOilBroth => "Fish Oil Broth",
            Self::PetFoodAlpha => "Pet Food Alpha",
            Self::PetFoodBeta => "Pet Food Beta",
            Self::PetFoodGamma => "Pet Food Gamma",
            Self::PetFoodDelta => "Pet Food Delta",
            Self::PetFoodEpsilon => "Pet Food Epsilon",
            Self::PetFoodZeta => "Pet Food Zeta",
            Self::PetRoborant => "Pet Roborant",
            Self::PetPoultice => "Pet Poultice",

            Self::BarfireScroll => "Scroll of Barfire",
            Self::BarblizzardScroll => "Scroll of Barblizzard",
            Self::BaraeroScroll => "Scroll of Baraero",
            Self::BarstoneScroll => "Scroll of Barstone",
            Self::BarthunderScroll => "Scroll of Barthunder",
            Self::BarwaterScroll => "Scroll of Barwater",
            Self::BarfiraScroll => "Scroll of Barfira",
            Self::BarblizzaraScroll => "Scroll of Barblizzara",
            Self::BaraeraScroll => "Scroll of Baraera",
            Self::BarstonraScroll => "Scroll of Barstonra",
            Self::BarthundraScroll => "Scroll of Barthundra",
            Self::BarwateraScroll => "Scroll of Barwatera",
            Self::BarsleepScroll => "Scroll of Barsleep",
            Self::BarpoisonScroll => "Scroll of Barpoison",
            Self::BarparalyzeScroll => "Scroll of Barparalyze",
            Self::BarblindScroll => "Scroll of Barblind",
            Self::BarsilenceScroll => "Scroll of Barsilence",
            Self::BarpetrifyScroll => "Scroll of Barpetrify",
            Self::BarvirusScroll => "Scroll of Barvirus",
            Self::RecallJugnerScroll => "Scroll of Recall-Jugner",
            Self::RecallPashhScroll => "Scroll of Recall-Pashh",
            Self::RecallMeriphScroll => "Scroll of Recall-Meriph",
            Self::BarsleepraScroll => "Scroll of Barsleepra",
            Self::BarpoisonraScroll => "Scroll of Barpoisonra",
            Self::BarparalyzraScroll => "Scroll of Barparalyzra",
            Self::BarblindraScroll => "Scroll of Barblindra",
            Self::BarsilenceraScroll => "Scroll of Barsilencera",
            Self::BarpetraScroll => "Scroll of Barpetra",
            Self::BarviraScroll => "Scroll of Barvira",
            Self::AuspiceScroll => "Scroll of Auspice",
            Self::PhalanxScroll => "Scroll of Phalanx",
            Self::PhalanxIIScroll => "Scroll of Phalanx II",
            Self::TeleportYhoatScroll => "Scroll of Teleport-Yhoat",
            Self::TeleportAltepScroll => "Scroll of Teleport-Altep",
            Self::TeleportHollaScroll => "Scroll of Teleport-Holla",
            Self::TeleportDemScroll => "Scroll of Teleport-Dem",
            Self::TeleportMeaScroll => "Scroll of Teleport-Mea",
            Self::ProtectraScroll => "Scroll of Protectra",
            Self::ProtectraIIScroll => "Scroll of Protectra II",
            Self::ProtectraIIIScroll => "Scroll of Protectra III",
            Self::ProtectraIVScroll => "Scroll of Protectra IV",
            Self::ProtectraVScroll => "Scroll of Protectra V",
            Self::ShellraScroll => "Scroll of Shellra",
            Self::ShellraIIScroll => "Scroll of Shellra II",
            Self::ShellraIIIScroll => "Scroll of Shellra III",
            Self::ShellraIVScroll => "Scroll of Shellra IV",
            Self::ShellraVScroll => "Scroll of Shellra V",
            Self::ReraiseScroll => "Scroll of Reraise",
            Self::InvisibleScroll => "Scroll of Invisible",
            Self::SneakScroll => "Scroll of Sneak",
            Self::DeodorizeScroll => "Scroll of Deodorize",
            Self::TeleportVahzlScroll => "Scroll of Teleport-Vahzl",
            Self::RaiseIIIScroll => "Scroll of Raise III",
            Self::ReraiseIIScroll => "Scroll of Reraise II",
            Self::ReraiseIIIScroll => "Scroll of Reraise III",
            Self::FlareScroll => "Scroll of Flare",
            Self::FlareIIScroll => "Scroll of Flare II",
            Self::FreezeScroll => "Scroll of Freeze",
            Self::FreezeIIScroll => "Scroll of Freeze II",
            Self::TornadoScroll => "Scroll of Tornado",
            Self::TornadoIIScroll => "Scroll of Tornado II",
            Self::QuakeScroll => "Scroll of Quake",
            Self::QuakeIIScroll => "Scroll of Quake II",
            Self::BurstScroll => "Scroll of Burst",
            Self::BurstIIScroll => "Scroll of Burst II",
            Self::FloodScroll => "Scroll of Flood",
            Self::FloodIIScroll => "Scroll of Flood II",
            Self::BioIIIScroll => "Scroll of Bio III",
            Self::BurnScroll => "Scroll of Burn",
            Self::FrostScroll => "Scroll of Frost",
            Self::ChokeScroll => "Scroll of Choke",
            Self::RaspScroll => "Scroll of Rasp",
            Self::ShockScroll => "Scroll of Shock",
            Self::DrownScroll => "Scroll of Drown",
            Self::RetraceScroll => "Scroll of Retrace",
            Self::BlazeSpikesScroll => "Scroll of Blaze Spikes",
            Self::IceSpikesScroll => "Scroll of Ice Spikes",
            Self::ShockSpikesScroll => "Scroll of Shock Spikes",
            Self::WarpScroll => "Scroll of Warp",
            Self::WarpIIScroll => "Scroll of Warp II",
            Self::EscapeScroll => "Scroll of Escape",
            Self::TractorScroll => "Scroll of Tractor",
            Self::BlindIIScroll => "Scroll of Blind II",

            Self::Shortbow => "Shortbow",
            Self::WrappedBow => "Wrapped Bow",
            Self::RapidBow => "Rapid Bow",
            Self::Longbow => "Longbow",
            Self::GreatBow => "Great Bow",
            Self::WarBow => "War Bow",
            Self::LightCrossbow => "Light Crossbow",
            Self::Zamburak => "Zamburak",
            Self::HeavyCrossbow => "Heavy Crossbow",
            Self::BanditsGun => "Bandit's Gun",
            Self::DeluxeCarbine => "Deluxe Carbine",
            Self::CoarseBoomerang => "Coarse Boomerang",
            Self::Boomerang => "Boomerang",
            Self::CombatCastersBoomerang => "Cmb.Cst. B'merang",
            Self::RisingSun => "Rising Sun",
            Self::StoneArrow => "Stone Arrow",
            Self::IronArrow => "Iron Arrow",
            Self::SilverArrow => "Silver Arrow",
            Self::BronzeBolt => "Bronze Bolt",
            Self::MythrilBolt => "Mythril Bolt",
            Self::DiaIIIScroll => "Scroll of Dia III",
            Self::SlowIIScroll => "Scroll of Slow II",
            Self::ParalyzeIIScroll => "Scroll of Paralyze II",
            Self::DarksteelBolt => "Darksteel Bolt",
            Self::Bullet => "Bullet",
            Self::IronBullet => "Iron Bullet",
            Self::Pebble => "Pebble",
            Self::Tathlum => "Tathlum",
            Self::Astragalos => "Astragalos",
            Self::Dart => "Dart",
            Self::Hyo => "Hyo",
            Self::DartPlus1 => "Dart +1",
            Self::MapleShield => "Maple Shield",
            Self::ElmShield => "Elm Shield",
            Self::MahoganyShield => "Mahogany Shield",
            Self::OakShield => "Oak Shield",
            Self::LeatherShield => "Leather Shield",
            Self::Aspis => "Aspis",
            Self::Targe => "Targe",
            Self::Buckler => "Buckler",
            Self::Hoplon => "Hoplon",

            Self::Claymore => "Claymore",
            Self::TwoHandedSword => "Two-Hand. Sword",
            Self::MythrilClaymore => "Mythril Claymore",
            Self::Greatsword => "Greatsword",
            Self::DarksteelClaymore => "Dst. Claymore",
            Self::Zweihander => "Zweihander",
            Self::BronzeAxe => "Bronze Axe",
            Self::Battleaxe => "Battleaxe",
            Self::WarPick => "War Pick",
            Self::MythrilAxe => "Mythril Axe",
            Self::DarksteelAxe => "Darksteel Axe",
            Self::DarksteelPick => "Darksteel Pick",
            Self::ButterflyAxe => "Butterfly Axe",
            Self::Greataxe => "Greataxe",
            Self::HeavyAxe => "Heavy Axe",
            Self::Kheten => "Kheten",
            Self::HeavyDarksteelAxe => "Heavy Dst. Axe",
            Self::BerserkersAxe => "Berserker's Axe",
            Self::BronzeZaghnal => "Bronze Zaghnal",
            Self::BrassZaghnal => "Brass Zaghnal",
            Self::Zaghnal => "Zaghnal",
            Self::MythrilZaghnal => "Mythril Zaghnal",
            Self::MandibularSickle => "Mandibular Sickle",
            Self::Harpoon => "Harpoon",
            Self::BronzeSpear => "Bronze Spear",
            Self::BrassSpear => "Brass Spear",
            Self::Spear => "Spear",
            Self::Halberd => "Halberd",
            Self::Partisan => "Partisan",
            Self::GoldenSpear => "Golden Spear",

            Self::BrassCap => "Brass Cap",
            Self::BrassHarness => "Brass Harness",
            Self::BrassMittens => "Brass Mittens",
            Self::BrassSubligar => "Brass Subligar",
            Self::BrassLeggings => "Brass Leggings",
            Self::PoetsCirclet => "Poet's Circlet",
            Self::LinenRobe => "Linen Robe",
            Self::LinenCuffs => "Linen Cuffs",
            Self::LinenSlops => "Linen Slops",
            Self::HollyClogs => "Holly Clogs",
            Self::BeetleMask => "Beetle Mask",
            Self::BeetleHarness => "Beetle Harness",
            Self::BeetleMittens => "Beetle Mittens",
            Self::BeetleSubligar => "Beetle Subligar",
            Self::BeetleLeggings => "Beetle Leggings",
            Self::WoolHat => "Wool Hat",
            Self::WoolRobe => "Wool Robe",
            Self::WoolCuffs => "Wool Cuffs",
            Self::WoolSlops => "Wool Slops",
            Self::ChestnutSabots => "Chestnut Sabots",
            Self::PaddedCap => "Padded Cap",
            Self::PaddedArmor => "Padded Armor",
            Self::IronMittens => "Iron Mittens",
            Self::IronSubligar => "Iron Subligar",
            Self::Leggings => "Leggings",
            Self::StuddedBandana => "Studded Bandana",
            Self::StuddedVest => "Studded Vest",
            Self::StuddedGloves => "Studded Gloves",
            Self::StuddedTrousers => "Studded Trousers",
            Self::StuddedBoots => "Studded Boots",
            Self::MythrilSallet => "Mythril Sallet",
            Self::MythrilBreastplate => "Mtl. Breastplate",
            Self::MythrilGauntlets => "Mythril Gauntlets",
            Self::MythrilCuisses => "Mythril Cuisses",
            Self::MythrilLeggings => "Mythril Leggings",
            Self::WoolCap => "Wool Cap",
            Self::WoolGambison => "Wool Gambison",
            Self::WoolBracers => "Wool Bracers",
            Self::WoolHose => "Wool Hose",
            Self::WoolSocks => "Wool Socks",
            Self::SilkHat => "Silk Hat",
            Self::SilkCoat => "Silk Coat",
            Self::SilkCuffs => "Silk Cuffs",
            Self::SilkSlops => "Silk Slops",
            Self::Pigaches => "Pigaches",
            Self::Bascinet => "Bascinet",
            Self::BattleJupon => "Battle Jupon",
            Self::BattleHose => "Battle Hose",
            Self::PlatinumBangles => "Platinum Bangles",
            Self::ClownsSubligar => "Clown's Subligar",
            Self::StyrneByrnie => "Styrne Byrnie",
            Self::VelaJustaucorps => "Vela Justaucorps",

            Self::BrassBaghnakhs => "Brass Baghnakhs",
            Self::MythrilClaws => "Mythril Claws",
            Self::Patas => "Patas",
            Self::BonePatas => "Bone Patas",
            Self::Tigerfangs => "Tigerfangs",
            Self::Dagger => "Dagger",
            Self::DarksteelKnife => "Darksteel Knife",
            Self::CermetKnife => "Cermet Knife",
            Self::HoplitesHarpe => "Hoplites Harpe",
            Self::BrassXiphos => "Brass Xiphos",
            Self::MythrilSword => "Mythril Sword",
            Self::KnightsSword => "Knight's Sword",
            Self::CermetSword => "Cermet Sword",
            Self::GoldSword => "Gold Sword",
            Self::BoneCudgel => "Bone Cudgel",
            Self::OakCudgel => "Oak Cudgel",
            Self::DarksteelMace => "Darksteel Mace",
            Self::HollyPole => "Holly Pole",
            Self::MahoganyPole => "Mahogany Pole",
            Self::EbonyPole => "Ebony Pole",

            Self::SanDorianFlag => "San d'Orian Flag",
            Self::ImperialStandard => "Imperial Standard",
            Self::BalrahnsRing => "Balrahn's Ring",
            Self::UlthalamsRing => "Ulthalam's Ring",
            Self::JalzahnsRing => "Jalzahn's Ring",
            Self::GloryCrown => "Glory Crown",
            Self::PrelateKey => "Prelate Key",
            Self::GhelsbaChestKey => "Ghelsba Chest Key",
            Self::PalboroughChestKey => "Palborough Chest Key",
            Self::GiddeusChestKey => "Giddeus Chest Key",
            Self::WarriorTestimony => "Warrior's Testimony",
            Self::MonkTestimony => "Monk's Testimony",
            Self::WhiteMageTestimony => "White Mage's Testimony",
            Self::BlackMageTestimony => "Black Mage's Testimony",
            Self::RedMageTestimony => "Red Mage's Testimony",
            Self::ThiefTestimony => "Thief's Testimony",
            Self::PaladinTestimony => "Paladin's Testimony",
            Self::ReprisalScroll => "Scroll of Reprisal",
            Self::RangerTestimony => "Ranger's Testimony",
            Self::SamuraiTestimony => "Samurai's Testimony",
            Self::Magoroku => "Magoroku",
            Self::MyochinKabuto => "Myochin Kabuto",
            Self::MyochinDomaru => "Myochin Domaru",
            Self::MyochinKote => "Myochin Kote",
            Self::MyochinHaidate => "Myochin Haidate",
            Self::MyochinSuneAte => "Myochin Sune-Ate",
            Self::SnipingBow => "Sniping Bow",
            Self::HuntersBeret => "Hunter's Beret",
            Self::HuntersJerkin => "Hunter's Jerkin",
            Self::HuntersBracers => "Hunter's Bracers",
            Self::HuntersBraccae => "Hunter's Braccae",
            Self::HuntersSocks => "Hunter's Socks",

            Self::DarkKnightTestimony => "Dark Knight's Testimony",
            Self::RavenScythe => "Raven Scythe",
            Self::ChaosBurgeonet => "Chaos Burgeonet",
            Self::ChaosCuirass => "Chaos Cuirass",
            Self::ChaosGauntlets => "Chaos Gauntlets",
            Self::ChaosFlanchard => "Chaos Flanchard",
            Self::ChaosSollerets => "Chaos Sollerets",
            Self::AbsorbStrScroll => "Scroll of Absorb-STR",
            Self::AbsorbDexScroll => "Scroll of Absorb-DEX",
            Self::AbsorbVitScroll => "Scroll of Absorb-VIT",
            Self::AbsorbAgiScroll => "Scroll of Absorb-AGI",
            Self::AbsorbIntScroll => "Scroll of Absorb-INT",
            Self::AbsorbMndScroll => "Scroll of Absorb-MND",
            Self::AbsorbChrScroll => "Scroll of Absorb-CHR",
            Self::AbsorbTpScroll => "Scroll of Absorb-TP",
            Self::AbsorbAccuracyScroll => "Scroll of Absorb-ACC",
            Self::DrainIIScroll => "Scroll of Drain II",
            Self::DreadSpikesScroll => "Scroll of Dread Spikes",

            Self::GallantSword => "Gallant Sword",
            Self::GallantCoronet => "Gallant Coronet",
            Self::GallantSurcoat => "Gallant Surcoat",
            Self::GallantGauntlets => "Gallant Gauntlets",
            Self::GallantBreeches => "Gallant Breeches",
            Self::GallantLeggings => "Gallant Leggings",
            Self::FieldNeck20 => "Field Neck 20",
            Self::FieldNeck40 => "Field Neck 40",
            Self::FieldNeck60 => "Field Neck 60",
            Self::FieldNeck75 => "Field Neck 75",
            Self::FieldMantle20 => "Field Mantle 20",
            Self::FieldMantle40 => "Field Mantle 40",
            Self::FieldMantle60 => "Field Mantle 60",
            Self::FieldMantle75 => "Field Mantle 75",
            Self::FieldBelt20 => "Field Belt 20",
            Self::FieldBelt40 => "Field Belt 40",
            Self::FieldBelt60 => "Field Belt 60",
            Self::FieldBelt75 => "Field Belt 75",
            Self::FieldEarring1 => "Field Earring 1",
            Self::FieldEarring25 => "Field Earring 25",
            Self::FieldEarring50 => "Field Earring 50",
            Self::FieldEarring75 => "Field Earring 75",
            Self::FieldRing25 => "Field Ring 25",
            Self::FieldRing50 => "Field Ring 50",
            Self::FieldCap65 => "Field Cap 65",
            Self::FieldCoat65 => "Field Coat 65",
            Self::FieldGloves65 => "Field Gloves 65",
            Self::FieldTrousers65 => "Field Trousers 65",
            Self::FieldBoots65 => "Field Boots 65",
            Self::FieldCap75 => "Field Cap 75",
            Self::FieldCoat75 => "Field Coat 75",
            Self::FieldGloves75 => "Field Gloves 75",
            Self::FieldTrousers75 => "Field Trousers 75",
            Self::FieldBoots75 => "Field Boots 75",
            Self::TerminalCesti => "Terminal Cesti",
            Self::TerminalDagger => "Terminal Dagger",
            Self::TerminalSword => "Terminal Sword",
            Self::TerminalGreatsword => "Terminal Great Sword",
            Self::TerminalAxe => "Terminal Axe",
            Self::TerminalGreatAxe => "Terminal Great Axe",
            Self::TerminalScythe => "Terminal Scythe",
            Self::TerminalPolearm => "Terminal Polearm",
            Self::TerminalClub => "Terminal Club",
            Self::TerminalStaff => "Terminal Staff",
            Self::TerminalBow => "Terminal Bow",
            Self::TerminalCrossbow => "Terminal Crossbow",
            Self::TerminalGun => "Terminal Gun",
            Self::TerminalReturning => "Terminal Returning",
            Self::TerminalThrown => "Terminal Thrown",
            Self::TerminalArrow => "Terminal Arrow",
            Self::TerminalBolt => "Terminal Bolt",
            Self::TerminalBullet => "Terminal Bullet",
            Self::TerminalShield => "Terminal Shield",
            Self::InitiateKatana => {
                crate::blade_gear::label(Self::InitiateKatana).expect("validated Wave B label")
            }
            Self::ScoutKatana => {
                crate::blade_gear::label(Self::ScoutKatana).expect("validated Wave B label")
            }
            Self::AdeptKatana => {
                crate::blade_gear::label(Self::AdeptKatana).expect("validated Wave B label")
            }
            Self::VeteranKatana => {
                crate::blade_gear::label(Self::VeteranKatana).expect("validated Wave B label")
            }
            Self::MasterKatana => {
                crate::blade_gear::label(Self::MasterKatana).expect("validated Wave B label")
            }
            Self::InitiateGreatKatana => {
                crate::blade_gear::label(Self::InitiateGreatKatana).expect("validated Wave B label")
            }
            Self::ScoutGreatKatana => {
                crate::blade_gear::label(Self::ScoutGreatKatana).expect("validated Wave B label")
            }
            Self::AdeptGreatKatana => {
                crate::blade_gear::label(Self::AdeptGreatKatana).expect("validated Wave B label")
            }
            Self::VeteranGreatKatana => {
                crate::blade_gear::label(Self::VeteranGreatKatana).expect("validated Wave B label")
            }
            Self::MasterGreatKatana => {
                crate::blade_gear::label(Self::MasterGreatKatana).expect("validated Wave B label")
            }

            Self::InstantWarp => "Instant Warp",
            Self::TonkoIchiScroll => "Tonko: Ichi",
            Self::UtsusemiIchiScroll => "Utsusemi: Ichi",
            Self::KatonIchiScroll => "Katon: Ichi",
            Self::HyotonIchiScroll => "Hyoton: Ichi",
            Self::HutonIchiScroll => "Huton: Ichi",
            Self::DotonIchiScroll => "Doton: Ichi",
            Self::RaitonIchiScroll => "Raiton: Ichi",
            Self::SuitonIchiScroll => "Suiton: Ichi",
            Self::KurayamiIchiScroll => "Kurayami: Ichi",
            Self::HojoIchiScroll => "Hojo: Ichi",
            Self::MonomiIchiScroll => "Monomi: Ichi",
            Self::DokumoriIchiScroll => "Dokumori: Ichi",
            Self::JubakuIchiScroll => "Jubaku: Ichi",
            Self::TonkoNiScroll => "Tonko: Ni",
            Self::UtsusemiNiScroll => "Utsusemi: Ni",
            Self::KatonNiScroll => "Katon: Ni",
            Self::HyotonNiScroll => "Hyoton: Ni",
            Self::HutonNiScroll => "Huton: Ni",
            Self::DotonNiScroll => "Doton: Ni",
            Self::RaitonNiScroll => "Raiton: Ni",
            Self::SuitonNiScroll => "Suiton: Ni",
            Self::KurayamiNiScroll => "Kurayami: Ni",
            Self::HojoNiScroll => "Hojo: Ni",
            Self::KatonSanScroll => "Katon: San",
            Self::HyotonSanScroll => "Hyoton: San",
            Self::HutonSanScroll => "Huton: San",
            Self::DotonSanScroll => "Doton: San",
            Self::RaitonSanScroll => "Raiton: San",
            Self::SuitonSanScroll => "Suiton: San",
            Self::Uchitake => "Uchitake",
            Self::Tsurara => "Tsurara",
            Self::KawahoriOgi => "Kawahori-Ogi",
            Self::Makibishi => "Makibishi",
            Self::Hiraishin => "Hiraishin",
            Self::MizuDeppo => "Mizu-Deppo",
            Self::Shihei => "Shihei",
            Self::Jusatsu => "Jusatsu",
            Self::Kaginawa => "Kaginawa",
            Self::SairuiRan => "Sairui-Ran",
            Self::Kodoku => "Kodoku",
            Self::ShinobiTabi => "Shinobi-Tabi",
            Self::SanjakuTenugui => "Sanjaku-Tenugui",
            Self::FireCard => "Fire Card",
            Self::IceCard => "Ice Card",
            Self::WindCard => "Wind Card",
            Self::EarthCard => "Earth Card",
            Self::ThunderCard => "Thunder Card",
            Self::WaterCard => "Water Card",
            Self::LightCard => "Light Card",
            Self::DarkCard => "Dark Card",
            Self::EchoDrops => "Echo Drops",
            Self::Antidote => "Antidote",
            Self::EyeDrops => "Eye Drops",
            Self::HolyWater => "Holy Water",
            Self::FiragaScroll => "Scroll of Firaga",
            Self::FiragaIIScroll => "Scroll of Firaga II",
            Self::FiragaIIIScroll => "Scroll of Firaga III",
            Self::BlizzagaScroll => "Scroll of Blizzaga",
            Self::BlizzagaIIScroll => "Scroll of Blizzaga II",
            Self::BlizzagaIIIScroll => "Scroll of Blizzaga III",
            Self::AerogaScroll => "Scroll of Aeroga",
            Self::AerogaIIScroll => "Scroll of Aeroga II",
            Self::AerogaIIIScroll => "Scroll of Aeroga III",
            Self::StonegaScroll => "Scroll of Stonega",
            Self::StonegaIIScroll => "Scroll of Stonega II",
            Self::StonegaIIIScroll => "Scroll of Stonega III",
            Self::ThundagaScroll => "Scroll of Thundaga",
            Self::ThundagaIIScroll => "Scroll of Thundaga II",
            Self::ThundagaIIIScroll => "Scroll of Thundaga III",
            Self::WatergaScroll => "Scroll of Waterga",
            Self::WatergaIIScroll => "Scroll of Waterga II",
            Self::WatergaIIIScroll => "Scroll of Waterga III",
            Self::AsceticsRing => "Ascetic's Ring",
            Self::HermitsRing => "Hermit's Ring",
            Self::SaintlyRing => "Saintly Ring",
            Self::CunningEarring => "Cunning Earring",
            Self::SmilodonRing => "Smilodon Ring",
            Self::HarvestEarring => "Harvest Earring",
            Self::HeimsEarring => "Heims Earring",
            Self::KshamaRingFour => "Kshama Ring No.4",
            Self::FlameRing => "Flame Ring",
            Self::AquaRing => "Aqua Ring",
            Self::SoilRing => "Soil Ring",
            Self::BreezeRing => "Breeze Ring",
            Self::ThunderRing => "Thunder Ring",
            Self::SnowRing => "Snow Ring",
            Self::StoneskinScroll => "Stoneskin Scroll",
            Self::EsunaScroll => "Scroll of Esuna",
            Self::SacrificeScroll => "Scroll of Sacrifice",
            Self::EraseScroll => "Scroll of Erase (provisional ID)",
            Self::BanishgaScroll => "Scroll of Banishga",
            Self::BanishgaIIScroll => "Scroll of Banishga II",
            Self::ReposeScroll => "Scroll of Repose",
            Self::CuraScroll => "Scroll of Cura",
            Self::HolyScroll => "Scroll of Holy",
            Self::HasteScroll => "Scroll of Haste",
            Self::BlinkScroll => "Scroll of Blink",
            Self::AquaveilScroll => "Scroll of Aquaveil",
            Self::StunScroll => "Scroll of Stun",
            Self::FlashScroll => "Scroll of Flash",
            Self::EnfireScroll => "Scroll of Enfire",
            Self::EnblizzardScroll => "Scroll of Enblizzard",
            Self::EnaeroScroll => "Scroll of Enaero",
            Self::EnstoneScroll => "Scroll of Enstone",
            Self::EnthunderScroll => "Scroll of Enthunder",
            Self::EnwaterScroll => "Scroll of Enwater",
            Self::EnfireIIScroll => "Scroll of Enfire II",
            Self::EnblizzardIIScroll => "Scroll of Enblizzard II",
            Self::EnaeroIIScroll => "Scroll of Enaero II",
            Self::EnstoneIIScroll => "Scroll of Enstone II",
            Self::EnthunderIIScroll => "Scroll of Enthunder II",
            Self::EnwaterIIScroll => "Scroll of Enwater II",
            Self::BanishScroll => "Scroll of Banish",
            Self::BanishIIScroll => "Scroll of Banish II",
            Self::BanishIIIScroll => "Scroll of Banish III",
            Self::PoisonaScroll => "Scroll of Poisona",
            Self::BlindnaScroll => "Scroll of Blindna",
            Self::ParalynaScroll => "Scroll of Paralyna",
            Self::SilenaScroll => "Scroll of Silena",
            Self::StonaScroll => "Scroll of Stona",
            Self::VirunaScroll => "Scroll of Viruna",
            Self::CursnaScroll => "Scroll of Cursna",
            Self::DiaScroll => "Scroll of Dia",
            Self::DiaIIScroll => "Scroll of Dia II",
            Self::DiagaScroll => "Scroll of Diaga",
            Self::SlowScroll => "Scroll of Slow",
            Self::ParalyzeScroll => "Scroll of Paralyze",
            Self::SilenceScroll => "Scroll of Silence",
            Self::GravityScroll => "Scroll of Gravity",
            Self::PoisonScroll => "Scroll of Poison",
            Self::PoisonIIScroll => "Scroll of Poison II",
            Self::BioScroll => "Scroll of Bio",
            Self::BioIIScroll => "Scroll of Bio II",
            Self::DrainScroll => "Scroll of Drain",
            Self::AspirScroll => "Scroll of Aspir",
            Self::SleepScroll => "Scroll of Sleep",
            Self::BlindScroll => "Scroll of Blind",
            Self::BindScroll => "Scroll of Bind",
            Self::SleepIIScroll => "Scroll of Sleep II",
            Self::DispelScroll => "Scroll of Dispel",
            Self::SleepgaScroll => "Scroll of Sleepga",
            Self::SleepgaIIScroll => "Scroll of Sleepga II",
            Self::PoisongaScroll => "Scroll of Poisonga",
            Self::ProtectScroll => "Scroll of Protect",
            Self::ProtectIIScroll => "Scroll of Protect II",
            Self::ProtectIIIScroll => "Scroll of Protect III",
            Self::ProtectIVScroll => "Scroll of Protect IV",
            Self::ShellScroll => "Scroll of Shell",
            Self::ShellIIScroll => "Scroll of Shell II",
            Self::ShellIIIScroll => "Scroll of Shell III",
            Self::ShellIVScroll => "Scroll of Shell IV",
            Self::RegenScroll => "Scroll of Regen",
            Self::RegenIIScroll => "Scroll of Regen II",
            Self::RegenIIIScroll => "Scroll of Regen III",
            Self::RefreshScroll => "Scroll of Refresh",
            Self::CuragaScroll => "Scroll of Curaga",
            Self::CuragaIIScroll => "Scroll of Curaga II",
            Self::CuragaIIIScroll => "Scroll of Curaga III",
            Self::CuragaIVScroll => "Scroll of Curaga IV",
            Self::RaiseScroll => "Scroll of Raise",
            Self::RaiseIIScroll => "Scroll of Raise II",
            Self::LauanShield => "Lauan Shield",
            Self::BronzeCap => "Bronze Cap",
            Self::BronzeHarness => "Bronze Harness",
            Self::BronzeMittens => "Bronze Mittens",
            Self::BronzeSubligar => "Bronze Subligar",
            Self::BronzeLeggings => "Bronze Leggings",
            Self::Circlet => "Circlet",
            Self::Robe => "Robe",
            Self::Cuffs => "Cuffs",
            Self::Slops => "Slops",
            Self::AshClogs => "Ash Clogs",
            Self::LeatherBandana => "Leather Bandana",
            Self::LeatherVest => "Leather Vest",
            Self::LeatherGloves => "Leather Gloves",
            Self::LeatherTrousers => "Leather Trousers",
            Self::LeatherHighboots => "Leather Highboots",
            Self::LeatherGorget => "Leather Gorget",
            Self::FeatherCollar => "Feather Collar",
            Self::LeatherBelt => "Leather Belt",
            Self::HekoObi => "Heko Obi",
            Self::Cape => "Cape",
            Self::RabbitMantle => "Rabbit Mantle",
            Self::KindredSeal => "Kindred's Seal",
            Self::BeastmensSeal => "Beastmen's Seal",
            Self::CloudyOrb => "Cloudy Orb",
            Self::SkyOrb => "Sky Orb",
            Self::StarOrb => "Star Orb",
            Self::CometOrb => "Comet Orb",
            Self::MoonOrb => "Moon Orb",
            Self::KindredsCrest => "Kindred's Crest",
            Self::HighKindredsCrest => "High Kindred's Crest",
            Self::AncientPapyrus => "Ancient Papyrus",
            Self::ExorayMold => "Exoray Mold",
            Self::BombCoal => "Bomb Coal",
            Self::BlackTigerFang => "Blk. Tiger Fang",
            Self::TigerHide => "Tiger Hide",
            Self::DelkfuttKey => "Delkfutt Key",
            Self::CoeurlMeat => "Coeurl Meat",
            Self::QuadavCharm => "Quadav Charm",
            Self::QuadavAuguryShell => "Quadav Augury Shell",
            Self::TenshodoInvite => "Tenshodo Invite",
            Self::YagudoFeather => "Yagudo Feather",
            Self::RockSalt => "Rock Salt",
            Self::MetalKnuckles => "Metal Knuckles",
            Self::Katars => "Katars",
            Self::MythrilDagger => "Mythril Dagger",
            Self::MythrilKnife => "Mythril Knife",
            Self::MythrilDegen => "Mythril Degen",
            Self::Longsword => "Longsword",
            Self::ChestnutClub => "Chestnut Club",
            Self::MythrilRod => "Mythril Rod",
            Self::ElmStaff => "Elm Staff",
            Self::OakPole => "Oak Pole",

            Self::CrystalBass => "Crystal Bass",
            Self::Cesti => "Cesti",
            Self::BronzeKnife => "Bronze Knife",
            Self::OnionDagger => "Onion Dagger",
            Self::OnionKnife => "Onion Knife",
            Self::Marguerite => "Marguerite",
            Self::ShakudoIngot => "Shakudo Ingot",
            Self::SquareOfBallonCloth => "Square of Ballon Cloth",
            Self::Iolite => "Iolite",
            Self::HighQualityEftSkin => "High Quality Eft Skin",
            Self::Rolanberry881 => "Rolanberry 881",
            Self::Rolanberry874 => "Rolanberry 874",
            Self::Rolanberry864 => "Rolanberry 864",
            Self::EngravedKey => "Engraved Key",
            Self::MoblinHotrok => "Moblin Hotrok",
            Self::SteamClock => "Steam Clock",
            Self::SilkwormEgg => "Silkworm Egg",
            Self::LumberingHorn => "Lumbering Horn",
            Self::RampagingHorn => "Rampaging Horn",
            Self::PileOfAnswerSheets => "Pile of Answer Sheets",
            Self::ScorpionStinger => "Scorpion Stinger",
            Self::StarmiteShell => "Starmite Shell",
            Self::MagickedSteel => "Magicked Steel",
            Self::SpruceLumber => "Spruce Lumber",
            Self::ExtraFineFile => "Extra-Fine File",
            Self::TenOfCups => "Ten of Cups",
            Self::SandCharm => "Sand Charm",
            Self::ClusterCore => "Cluster Core",
            Self::DemonPen => "Demon Pen",
            Self::PinchOfHoaryBombAsh => "Pinch of Hoary Bomb Ash",
            Self::Tremorstone => "Tremorstone",
            Self::BrokenLuShangsFishingRod => "Broken Lu Shang's Fishing Rod",
            Self::DishOfGusgenClay => "Dish of Gusgen Clay",
            Self::RustyMedal => "Rusty Medal",
            Self::FrayedArrow => "Frayed Arrow",
            Self::TuftOfColorfulHair => "Tuft of Colorful Hair",
            Self::Hydrangea => "Hydrangea",
            Self::MorbolgerVine => "Morbolger Vine",
            Self::OnionSword => "Onion Sword",
            Self::BronzeSword => "Bronze Sword",
            Self::OnionRod => "Onion Rod",
            Self::OnionStaff => "Onion Staff",
            Self::AshStaff => "Ash Staff",
            Self::TrailToken => "Trail Token",
            Self::TrainingSalve => "Training Salve",
            Self::TrainingBlade => "Training Blade",
            Self::HealingPrimer => "Healing Primer",
            Self::ElementalPrimer => "Elemental Primer",
            Self::CureIIScroll => "Cure II scroll",
            Self::CureIIIScroll => "Cure III scroll",
            Self::CureIVScroll => "Cure IV scroll",
            Self::CureVScroll => "Cure V scroll",
            Self::FireScroll => "Fire scroll",
            Self::FireIIScroll => "Fire II scroll",
            Self::FireIIIScroll => "Fire III scroll",
            Self::FireIVScroll => "Fire IV scroll",
            Self::BlizzardScroll => "Blizzard scroll",
            Self::BlizzardIIScroll => "Blizzard II scroll",
            Self::BlizzardIIIScroll => "Blizzard III scroll",
            Self::BlizzardIVScroll => "Blizzard IV scroll",
            Self::AeroScroll => "Aero scroll",
            Self::AeroIIScroll => "Aero II scroll",
            Self::AeroIIIScroll => "Aero III scroll",
            Self::AeroIVScroll => "Aero IV scroll",
            Self::StoneIIScroll => "Stone II scroll",
            Self::StoneIIIScroll => "Stone III scroll",
            Self::StoneIVScroll => "Stone IV scroll",
            Self::ThunderScroll => "Thunder scroll",
            Self::ThunderIIScroll => "Thunder II scroll",
            Self::ThunderIIIScroll => "Thunder III scroll",
            Self::ThunderIVScroll => "Thunder IV scroll",
            Self::WaterScroll => "Water scroll",
            Self::WaterIIScroll => "Water II scroll",
            Self::WaterIIIScroll => "Water III scroll",
            Self::WaterIVScroll => "Water IV scroll",
            Self::CureScroll => "Scroll of Cure",
            Self::StoneScroll => "Scroll of Stone",
            Self::RabbitHide => "Rabbit Hide",
            Self::BombAsh => "Bomb Ash",
            Self::BatFang => "Bat Fang",
            Self::BatWing => "Bat Wing",
            Self::BirdFeather => "Bird Feather",
            Self::Sleepshroom => "Sleepshroom",
            Self::InsectWing => "Insect Wing",
            Self::LizardSkin => "Lizard Skin",
            Self::LizardTail => "Lizard Tail",
            Self::AnimalGlue => "Animal Glue",
            Self::OrcishAxe => "Orcish Axe",
            Self::OrcishMailScales => "Orcish Mail Scales",
            Self::DamselflyWorm => "Damselfly Worm",
            Self::MagickedSkull => "Magicked Skull",
            Self::CrabApron => "Crab Apron",
            Self::MineGravel => "Mine Gravel",
            Self::MythrilSand => "Mythril Sand",
            Self::Pickaxe => "Pickaxe",
            Self::ParanaShield => "Parana Shield",
            Self::FightersAxe => "Fighter's Axe",
            Self::FightersMask => "Fighter's Mask",
            Self::FightersLorica => "Fighter's Lorica",
            Self::FightersMufflers => "Fighter's Mufflers",
            Self::FightersCuisses => "Fighter's Cuisses",
            Self::FightersCalligae => "Fighter's Calligae",
            Self::TempleCesti => "Temple Cesti",
            Self::TempleCrown => "Temple Crown",
            Self::TempleCyclas => "Temple Cyclas",
            Self::TempleGloves => "Temple Gloves",
            Self::TempleHose => "Temple Hose",
            Self::TempleGaiters => "Temple Gaiters",
            Self::HealersHammer => "Healer's Hammer",
            Self::HealersCap => "Healer's Cap",
            Self::HealersBriault => "Healer's Briault",
            Self::HealersMitts => "Healer's Mitts",
            Self::HealersTights => "Healer's Tights",
            Self::HealersDuckbills => "Healer's Duckbills",
            Self::WizardsWand => "Wizard's Wand",
            Self::WizardsPetasos => "Wizard's Petasos",
            Self::WizardsCoat => "Wizard's Coat",
            Self::WizardsGloves => "Wizard's Gloves",
            Self::WizardsTonban => "Wizard's Tonban",
            Self::WizardsSabots => "Wizard's Sabots",
            Self::WarlocksSword => "Warlock's Sword",
            Self::WarlocksChapeau => "Warlock's Chapeau",
            Self::WarlocksTabard => "Warlock's Tabard",
            Self::WarlocksGloves => "Warlock's Gloves",
            Self::WarlocksTights => "Warlock's Tights",
            Self::WarlocksBoots => "Warlock's Boots",
            Self::RoguesKnife => "Rogue's Knife",
            Self::RoguesBonnet => "Rogue's Bonnet",
            Self::RoguesVest => "Rogue's Vest",
            Self::RoguesArmlets => "Rogue's Armlets",
            Self::RoguesCulottes => "Rogue's Culottes",
            Self::RoguesPoulaines => "Rogue's Poulaines",
            Self::AuthoredHasteGear => "Authored Haste Gear",
            Self::AuthoredRefreshGear => "Authored Refresh Gear",
            Self::AuthoredRegainGear => "Authored Regain Gear",
            Self::AuthoredEnmityGear => "Authored Enmity Gear",
            Self::AuthoredRangedAmmo => "Authored Ranged Ammo",
            Self::AuthoredRangedWeapon => "Authored Ranged Weapon",
            Self::ShellVScroll => "Scroll of Shell V",
            Self::BaramnesiaScroll => "Scroll of Baramnesia",
            Self::BaramnesraScroll => "Scroll of Baramnesra",
            Self::PoisongaIIScroll => "Scroll of Poisonga II",
            Self::AspirIIScroll => "Scroll of Aspir II",
            Self::CrusadeScroll => "Scroll of Crusade",
            Self::RegenIVScroll => "Scroll of Regen IV",
            Self::FiraScroll => "Scroll of Fira",
            Self::FiraIIScroll => "Scroll of Fira II",
            Self::BlizzaraScroll => "Scroll of Blizzara",
            Self::BlizzaraIIScroll => "Scroll of Blizzara II",
            Self::AeraScroll => "Scroll of Aera",
            Self::AeraIIScroll => "Scroll of Aera II",
            Self::StoneraScroll => "Scroll of Stonera",
            Self::StoneraIIScroll => "Scroll of Stonera II",
            Self::ThundaraScroll => "Scroll of Thundara",
            Self::ThundaraIIScroll => "Scroll of Thundara II",
            Self::WateraScroll => "Scroll of Watera",
            Self::WateraIIScroll => "Scroll of Watera II",
            Self::CureVIScroll => "Scroll of Cure VI",
            Self::CuragaVScroll => "Scroll of Curaga V",
            Self::HolyIIScroll => "Scroll of Holy II",
            Self::ProtectVScroll => "Scroll of Protect V",
            Self::FireVScroll => "Scroll of Fire V",
            Self::BlizzardVScroll => "Scroll of Blizzard V",
            Self::AeroVScroll => "Scroll of Aero V",
            Self::StoneVScroll => "Scroll of Stone V",
            Self::ThunderVScroll => "Scroll of Thunder V",
            Self::WaterVScroll => "Scroll of Water V",
            Self::RefreshIIScroll => "Scroll of Refresh II",
            Self::CuraIIScroll => "Scroll of Cura II",
            Self::CuraIIIScroll => "Scroll of Cura III",
            Self::FirajaScroll => "Scroll of Firaja",
            Self::BlizzajaScroll => "Scroll of Blizzaja",
            Self::AerojaScroll => "Scroll of Aeroja",
            Self::StonejaScroll => "Scroll of Stoneja",
            Self::ThundajaScroll => "Scroll of Thundaja",
            Self::WaterjaScroll => "Scroll of Waterja",
            Self::RegenVScroll => "Scroll of Regen V",
            Self::GeomancyGalero => "Geomancy Galero",
            Self::GeomancyTunic => "Geomancy Tunic",
            Self::GeomancyMitaines => "Geomancy Mitaines",
            Self::GeomancyPants => "Geomancy Pants",
            Self::GeomancySandals => "Geomancy Sandals",
            Self::RuneistBandeau => "Runeist Bandeau",
            Self::RuneistCoat => "Runeist Coat",
            Self::RuneistMitons => "Runeist Mitons",
            Self::RuneistTrousers => "Runeist Trousers",
            Self::RuneistBottes => "Runeist Bottes",
            Self::BaguaGalero => "Bagua Galero",
            Self::BaguaTunic => "Bagua Tunic",
            Self::BaguaMitaines => "Bagua Mitaines",
            Self::BaguaPants => "Bagua Pants",
            Self::BaguaSandals => "Bagua Sandals",
            Self::FutharkBandeau => "Futhark Bandeau",
            Self::FutharkCoat => "Futhark Coat",
            Self::FutharkMitons => "Futhark Mitons",
            Self::FutharkTrousers => "Futhark Trousers",
            Self::FutharkBoots => "Futhark Boots",
            Self::AzimuthHood => "Azimuth Hood",
            Self::AzimuthCoat => "Azimuth Coat",
            Self::AzimuthGloves => "Azimuth Gloves",
            Self::AzimuthTights => "Azimuth Tights",
            Self::AzimuthGaiters => "Azimuth Gaiters",
            Self::ErilazGalea => "Erilaz Galea",
            Self::ErilazSurcoat => "Erilaz Surcoat",
            Self::ErilazGauntlets => "Erilaz Gauntlets",
            Self::ErilazLegGuards => "Erilaz Leg Guards",
            Self::ErilazGreaves => "Erilaz Greaves",
            Self::MatreBell => "Matre Bell",
            Self::FiliaeBell => "Filiae Bell",
            Self::EminentBell => "Eminent Bell",
            Self::NepoteBell => "Nepote Bell",
            Self::Dunna => "Dunna",
            Self::SowiloClaymore => "Sowilo Claymore",
            Self::PlumeDor => "Plume d'Or",
            Self::GnoleClaw => "Gnole Claw",
            Self::Deathstone => "Deathstone",
            Self::Angelstone => "Angelstone",
            Self::Elixir => "Elixir",
            Self::FullmetalBullet => "Fullmetal Bullet",
            Self::AdamanIngot => "Adaman Ingot",
            Self::MolybdenumIngot => "Molybdenum Ingot",
            Self::OrichalcumIngot => "Orichalcum Ingot",
            Self::AngelSkinOrb => "Angel Skin Orb",
            Self::SquareOfFoulard => "Square of Foulard",
            Self::OxbloodOrb => "Oxblood Orb",
            Self::Lilac => "Lilac",
            Self::GoliathWorm => "Goliath Worm",
            Self::IcarusWing => "Icarus Wing",
            Self::RamStaff => "Ram Staff",
            Self::StoicEarring => "Stoic Earring",
            Self::UnfetteredRing => "Unfettered Ring",
            Self::TemperedChain => "Tempered Chain",
            Self::PotentBelt => "Potent Belt",
            Self::MiraculousCape => "Miraculous Cape",
            Self::AmirKolluks => "Amir Kolluks",
            Self::PahluwanQalansuwa => "Pln. Qalansuwa",
            Self::YigitSeraweels => "Yigit Seraweels",
            Self::AntivenomEarring => "Antivenom Earring",
            Self::EbullientRing => "Ebullient Ring",
            Self::EnlightenedChain => "Enlightened Chain",
            Self::SpectralBelt => "Spectral Belt",
            Self::BullseyeCape => "Bullseye Cape",
            Self::YigitGages => "Yigit Gages",
            Self::AmirBoots => "Amir Boots",
            Self::PahluwanSeraweels => "Pln. Seraweels",
            Self::InsomniaEarring => "Insomnia Earring",
            Self::HaleRing => "Hale Ring",
            Self::ChivalrousChain => "Chivalrous Chain",
            Self::PreciseBelt => "Precise Belt",
            Self::IntensifyingCape => "Intensifying Cape",
            Self::PahluwanDastanas => "Pln. Dastanas",
            Self::YigitCrackows => "Yigit Crackows",
            Self::AmirKorazin => "Amir Korazin",
            Self::VisionEarring => "Vision Earring",
            Self::UnyieldingRing => "Unyielding Ring",
            Self::FortifiedChain => "Fortified Chain",
            Self::ResoluteBelt => "Resolute Belt",
            Self::BushidoCape => "Bushido Cape",
            Self::AmirPuggaree => "Amir Puggaree",
            Self::PahluwanCrackows => "Pln. Crackows",
            Self::YigitGomlek => "Yigit Gomlek",
            Self::VelocityEarring => "Velocity Earring",
            Self::GarrulousRing => "Garrulous Ring",
            Self::GrandioseChain => "Grandiose Chain",
            Self::HurlingBelt => "Hurling Belt",
            Self::InvigoratingCape => "Invigorating Cape",
            Self::YigitTurban => "Yigit Turban",
            Self::AmirDirs => "Amir Dirs",
            Self::PahluwanKhazagand => "Pln. Khazagand",
            Self::RoyalArchersLongbow => "Ryl.Arc. Longbow",
            Self::RoyalArchersSword => "Ryl.Arc. Sword",
            Self::RoyalFootmansBandana => "Ryl.Ftm. Bandana",
            Self::RoyalFootmansGloves => "Ryl.Ftm. Gloves",
            Self::RoyalFootmansBoots => "Ryl.Ftm. Boots",
            Self::RoyalArchersCesti => "Ryl.Arc. Cesti",
            Self::RoyalFootmansTunic => "Ryl.Ftm. Tunic",
            Self::RoyalSpearmansSpear => "Ryl.Spr. Spear",
            Self::RoyalFootmansVest => "Ryl.Ftm. Vest",
            Self::RoyalFootmansTrousers => "Ryl.Ftm. Trousers",
            Self::RoyalSpearmansHorn => "Ryl.Spr. Horn",
            Self::RoyalFootmansClogs => "Ryl.Ftm. Clogs",
            Self::RoyalSquiresHalberd => "Ryl.Sqr. Halberd",
            Self::RoyalSquiresHelm => "Ryl. Squire's Helm",
            Self::RoyalSquiresMufflers => "Ryl.Sqr. Mufflers",
            Self::RoyalSquiresSollerets => "Ryl.Sqr. Sollerets",
            Self::RoyalSquiresDagger => "Ryl.Sqr. Dagger",
            Self::RoyalSquiresMace => "Ryl.Sqr. Mace",
            Self::RoyalSwordsmansBlade => "Ryl.Swd. Blade",
            Self::RoyalSquiresChainmail => "Ryl.Sqr. Chainmail",
            Self::RoyalSquiresBreeches => "Ryl.Sqr. Breeches",
            Self::RoyalSquiresRobe => "Ryl.Sqr. Robe",
            Self::RoyalKnightArmyLance => "R.K. Army Lance",
            Self::TempleKnightArmySword => "T.K. Army Sword",
            Self::RoyalKnightsMufflers => "Ryl.Kgt. Mufflers",
            Self::RoyalKnightsSollerets => "Ryl.Kgt. Sollerets",
            Self::RoyalKnightsBelt => "Ryl.Kgt. Belt",
            Self::RoyalKnightsCloak => "Ryl.Kgt. Cloak",
            Self::LegionnairesKnuckles => "Lgn. Knuckles",
            Self::LegionnairesCrossbow => "Lgn. Crossbow",
            Self::LegionnairesAxe => "Legionnaire's Axe",
            Self::LegionnairesCap => "Legionnaire's Cap",
            Self::LegionnairesMittens => "Lgn. Mittens",
            Self::LegionnairesLeggings => "Lgn. Leggings",
            Self::LegionnairesStaff => "Lgn. Staff",
            Self::LegionnairesScythe => "Lgn. Scythe",
            Self::DecurionsHammer => "Decurion's Hammer",
            Self::LegionnairesHarness => "Lgn. Harness",
            Self::LegionnairesSubligar => "Lgn. Subligar",
            Self::DecurionsDagger => "Decurion's Dagger",
            Self::CenturionsAxe => "Centurion's Axe",
            Self::CenturionsVisor => "Centurion's Visor",
            Self::CenturionsScaleMail => "Ctr. Scale Mail",
            Self::CenturionsFingerGauntlets => "Ctr. F. Gauntlets",
            Self::CenturionsCuisses => "Ctr. Cuisses",
            Self::CenturionsGreaves => "Ctr. Greaves",
            Self::CenturionsSword => "Centurion's Sword",
            Self::LegionnairesCirclet => "Lgn. Circlet",
            Self::JuniorMusketeersTuck => "Jr.Msk. Tuck",
            Self::IronMusketeersArmet => "Irn.Msk. Armet",
            Self::IronMusketeersGauntlets => "Irn.Msk. Gauntlets",
            Self::IronMusketeersSabatons => "Irn.Msk. Sabatons",
            Self::IronMusketeersGambison => "Irn.Msk. Gambison",
            Self::JuniorMusketeersChakram => "Jr.Msk. Chakram",
            Self::MusketeersSword => "Musketeer's Sword",
            Self::IronMusketeersCuirass => "Irn.Msk. Cuirass",
            Self::IronMusketeersCuisses => "Irn.Msk. Cuisses",
            Self::MusketeersPole => "Musketeer's Pole",
            Self::MusketeerGun => "Musketeer Gun",
            Self::FreeswordsBow => "Freesword's Bow",
            Self::FreeswordsClub => "Freesword's Club",
            Self::FreeswordsBaghnakhs => "Fsd. Baghnakhs",
            Self::FreeswordsSlops => "Freesword's Slops",
            Self::FreeswordsStaff => "Freesword's Staff",
            Self::MercenarysPole => "Mercenary's Pole",
            Self::MercenarysHachimaki => "Mrc. Hachimaki",
            Self::MercenarysGi => "Mercenary's Gi",
            Self::MercenarysTekko => "Mrc. Tekko",
            Self::MercenarysSitabaki => "Mrc. Sitabaki",
            Self::MercenarysKyahan => "Mrc. Kyahan",
            Self::MercenarysKnife => "Mercenary's Knife",
            Self::MercenarysGreatsword => "Mrc. Greatsword",
            Self::MercenaryCaptainsScythe => "Mrc.Cpt. Scythe",
            Self::MercenaryCaptainsHeadgear => "Mrc.Cpt. Headgear",
            Self::MercenaryCaptainsDoublet => "Mrc.Cpt. Doublet",
            Self::MercenaryCaptainsGloves => "Mrc.Cpt. Gloves",
            Self::MercenaryCaptainsHose => "Mrc.Cpt. Hose",
            Self::MercenaryCaptainsGaiters => "Mrc.Cpt. Gaiters",
            Self::MercenaryCaptainsKukri => "Mrc.Cpt. Kukri",
            Self::CombatCastersDagger => "Cmb.Cst. Dagger",
            Self::CombatCastersCloak => "Cmb.Cst. Cloak",
            Self::CombatCastersMitts => "Cmb.Cst. Mitts",
            Self::CombatCastersSlacks => "Cmb.Cst. Slacks",
            Self::CombatCastersShoes => "Cmb.Cst. Shoes",
            Self::CombatCastersScimitar => "Cmb.Cst. Scimitar",
            Self::CombatCastersAxe => "Cmb.Cst. Axe",
            Self::TacticianMagiciansWand => "Tct.Mag. Wand",
            Self::TacticianMagiciansHat => "Tct.Mgc. Hat",
            Self::TacticianMagiciansCoat => "Tct.Mgc. Coat",
            Self::TacticianMagiciansCuffs => "Tct.Mgc. Cuffs",
            Self::TacticianMagiciansSlops => "Tct.Mgc. Slops",
            Self::TacticianMagiciansPigaches => "Tct.Mgc. Pigaches",
            Self::TacticianMagiciansEspadon => "Tct.Mag. Espadon",
            Self::TacticianMagiciansHooks => "Tct.Mag. Hooks",
            Self::YigitBulawa => "Yigit Bulawa",
            Self::ImperialBhuj => "Imperial Bhuj",
            Self::PahluwanPatas => "Pahluwan Patas",
            Self::StormTulwar => "Storm Tulwar",
            Self::ImperialNeza => "Imperial Neza",
            Self::StormTabar => "Storm Tabar",
            Self::ImperialPole => "Imperial Pole",
            Self::Doombringer => "Doombringer",
            Self::Sayosamonji => "Sayosamonji",
            Self::Khanjar => "Khanjar",
            Self::Hotarumaru => "Hotarumaru",
            Self::ImperialGun => "Imperial Gun",
            Self::ImperialKaman => "Imperial Kaman",
            Self::StormZaghnal => "Storm Zaghnal",
            Self::StormFife => "Storm Fife",
            Self::SturdyAxe => "Sturdy Axe",
            Self::BurningFists => "Burning Fists",
            Self::Werebuster => "Werebuster",
            Self::MagesStaff => "Mage's Staff",
            Self::VorpalSword => "Vorpal Sword",
            Self::Swordbreaker => "Swordbreaker",
            Self::BraveBlade => "Brave Blade",
            Self::DeathSickle => "Death Sickle",
            Self::DoubleAxe => "Double Axe",
            Self::DancingDagger => "Dancing Dagger",
            Self::KillerBow => "Killer Bow",
            Self::Windslicer => "Windslicer",
            Self::SasukeKatana => "Sasuke Katana",
            Self::RadiantLance => "Radiant Lance",
            Self::ScepterStaff => "Scepter Staff",
            Self::Wightslayer => "Wightslayer",
            Self::Quicksilver => "Quicksilver",
            Self::MainGauche => "Main Gauche",
            Self::ElderStaff => "Elder Staff",
            Self::RepublicanSilverMedal => "Republican Silver Medal",
            Self::GoblinBelt => "Goblin Belt",
            Self::SuperReraiser => "Super Reraiser",
            Self::FourthStaff => "Fourth Staff",
            Self::AnglersCassoulet => "Angler's Cassoulet",
            Self::VileElixir => "Vile Elixir",
            Self::VileElixirPlusOne => "Vile Elixir +1",
            Self::JeunoanFlag => "Jeunoan Flag",
            Self::SprintersShoes => "Sprinter's Shoes",
            Self::HumeTunic => "Hume Tunic",
            Self::HumeVest => "Hume Vest",
            Self::ElvaanJerkin => "Elvaan Jerkin",
            Self::ElvaanBodice => "Elvaan Bodice",
            Self::TarutaruKaftan => "Tarutaru Kaftan",
            Self::MithranSeparates => "Mithran Separates",
            Self::GalkanSurcoat => "Galkan Surcoat",
            Self::HumeMGloves => "Hume M Gloves",
            Self::ElvaanGloves => "Elvaan Gloves",
            Self::TarutaruMitts => "Tarutaru Mitts",
            Self::MithranGauntlets => "Mithran Gauntlets",
            Self::GalkanBracers => "Galkan Bracers",
            Self::ElvaanGauntlets => "Elvaan Gauntlets",
            Self::HumeFGloves => "Hume F Gloves",
            Self::HumeSlacks => "Hume Slacks",
            Self::HumePants => "Hume Pants",
            Self::ElvaanMChausses => "Elv. M Chausses",
            Self::TarutaruBraccae => "Tarutaru Braccae",
            Self::MithranLoincloth => "Mithran Loincloth",
            Self::GalkanBraguette => "Galkan Braguette",
            Self::ElvaanFChausses => "Elvaan F Chausses",
            Self::HumeMBoots => "Hume M Boots",
            Self::ElvaanMLedelsens => "Elv. M Ledelsens",
            Self::TarutaruClomps => "Tarutaru Clomps",
            Self::MithranGaiters => "Mithran Gaiters",
            Self::GalkanSandals => "Galkan Sandals",
            Self::HumeFBoots => "Hume F Boots",
            Self::ElvaanFLedelsens => "Elv. F Ledelsens",
            Self::WhiteBelt => "White Belt",
            Self::SanDorianRing => "San d'Orian Ring",
            Self::WindurstianRing => "Windurstian Ring",
            Self::BastokanRing => "Bastokan Ring",
            Self::HiElixir => "Hi-Elixir",
            Self::StarGlobe => "Star Globe",
            Self::CarbonFishingRod => "Carbon Fishing Rod",
            Self::BastokanFlag => "Bastokan Flag",
            Self::WindurstianFlag => "Windurstian Flag",
            Self::AshuraNecklace => "Ashura Necklace",
            Self::ImperialBronzePiece => "Imperial Bronze Piece",
            Self::ImperialSilverPiece => "Imperial Silver Piece",
            Self::ImperialMythrilPiece => "Imperial Mythril Piece",
            Self::ImperialGoldPiece => "Imperial Gold Piece",
            Self::DucalGuardsRing => "Ducal Guard's Ring",
            Self::TavnazianRing => "Tavnazian Ring",
            Self::RajasRing => "Rajas Ring",
            Self::SattvaRing => "Sattva Ring",
            Self::TamasRing => "Tamas Ring",
            Self::StaticEarring => "Static Earring",
            Self::MagneticEarring => "Magnetic Earring",
            Self::HollowEarring => "Hollow Earring",
            Self::EtherealEarring => "Ethereal Earring",
            Self::Hatchet => "Hatchet",
            Self::BehemothHorn => "Behemoth Horn",
            Self::CipherSemih => "Cipher: Semih",
            Self::BeePollen => "Bee Pollen",
            Self::MandraDewdrop => "Mandragora Dewdrop",
            Self::CipherHalver => "Cipher: Halver",
            Self::CipherLionII => "Cipher: Lion II",
            Self::CipherZeidII => "Cipher: Zeid II",
            Self::CipherTenzenII => "Cipher: Tenzen II",
            Self::CipherPrisheII => "Cipher: Prishe II",
            Self::CipherAbquhbah => "Cipher: Abquhbah",
            Self::CipherNashmeiraII => "Cipher: Nashmeira II",
            Self::CipherLilisetteII => "Cipher: Lilisette II",
            Self::CipherRahal => "Cipher: Rahal",
            Self::CipherKukki => "Cipher: Kukki",
            Self::CipherMakki => "Cipher: Makki",
            Self::CipherOvjang => "Cipher: Ovjang",
            Self::CipherMnejing => "Cipher: Mnejing",
            // re817: the owned names of the field drop items.
            _ => drop_items::label(self),
        }
    }
}
#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
pub struct Stack {
    pub item: Option<Item>,
    pub count: u16,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Bag {
    pub stacks: [Stack; CAPACITY],
    pub weapon: Option<Item>,
    expanded: bool,
    pub loadout: crate::loadout::Loadout,
}
/// Legacy prototypes keep eight slots until an explicit campaign migration.
pub const LEGACY_CAPACITY: usize = 8;
pub const CAPACITY: usize = 30;
pub const LEGACY_RECORD_SIZE: usize = LEGACY_CAPACITY * 8;
pub const EXTENSION_SIZE: usize = 8 + (CAPACITY - LEGACY_CAPACITY) * 8;
impl Default for Bag {
    fn default() -> Self {
        let mut bag = Self {
            stacks: [Stack::default(); CAPACITY],
            weapon: None,
            expanded: false,
            loadout: Default::default(),
        };
        bag.add(Item::TrainingSalve, 3);
        bag
    }
}
/// The rescue drill can deliver a spare Bronze Sword to an already armed player.
pub const fn weapon_limit(item: Item) -> u16 {
    if crate::gear_extensions::paired(item)
        || matches!(
            item,
            Item::BronzeSword
                | Item::AsceticsRing
                | Item::HermitsRing
                | Item::SaintlyRing
                | Item::CunningEarring
                | Item::SmilodonRing
                | Item::FlameRing
                | Item::AquaRing
                | Item::SoilRing
                | Item::BreezeRing
                | Item::ThunderRing
                | Item::SnowRing
        )
    {
        2
    } else {
        1
    }
}
impl Bag {
    pub fn equipped(&self, slot: crate::loadout::Slot) -> Option<Item> {
        if slot == crate::loadout::Slot::Main {
            self.weapon
        } else {
            self.loadout.get(slot)
        }
    }
    pub fn equipped_count(&self, item: Item) -> u16 {
        crate::loadout::Slot::ALL
            .into_iter()
            .filter(|s| self.equipped(*s) == Some(item))
            .count() as u16
    }
    pub fn enable_loadout(
        &mut self,
        career: crate::jobs::Career,
        journey: Journey,
    ) -> Result<bool, String> {
        self.validate(journey)?;
        self.loadout.validate(*self, career)?;
        if self.loadout.enabled() {
            return Ok(false);
        }
        self.expand(career, journey)?;
        self.loadout.enable();
        Ok(true)
    }
    pub fn equip_slot(
        &mut self,
        slot: crate::loadout::Slot,
        item: Option<Item>,
        career: crate::jobs::Career,
    ) -> bool {
        if !self.loadout.enabled() || self.equipped(slot) == item {
            return false;
        }
        if slot == crate::loadout::Slot::Main {
            return self.equip(item, career);
        }
        if item.is_some_and(|i| {
            !crate::loadout::allowed(career, slot, i) || self.count(i) <= self.equipped_count(i)
        }) {
            return false;
        }
        if slot == crate::loadout::Slot::Sub
            && item.is_some()
            && crate::loadout::two_handed(self.weapon)
        {
            return false;
        }
        self.loadout.set(slot, item);
        true
    }
    pub fn reconcile_loadout(&mut self, career: crate::jobs::Career) {
        for slot in crate::loadout::Slot::ALL.into_iter().skip(1) {
            if self
                .equipped(slot)
                .is_some_and(|i| !crate::loadout::allowed(career, slot, i))
            {
                self.loadout.set(slot, None);
            }
        }
        if crate::loadout::two_handed(self.weapon) {
            self.loadout.set(crate::loadout::Slot::Sub, None);
        }
    }
    pub fn capacity(&self) -> usize {
        if self.expanded {
            CAPACITY
        } else {
            LEGACY_CAPACITY
        }
    }
    pub fn expanded(&self) -> bool {
        self.expanded
    }
    pub fn used(&self) -> usize {
        self.stacks.iter().filter(|s| s.item.is_some()).count()
    }
    /// Capacity changes only; no items, equipment or progress are granted.
    pub fn expand(
        &mut self,
        career: crate::jobs::Career,
        journey: Journey,
    ) -> Result<bool, String> {
        self.validate(journey)?;
        career.validate(crate::job_content::rules_for(career)?)?;
        if !crate::campaign::nation_play(career.campaign()) {
            return Err("Expanded inventory requires a San d'Oria campaign character.".into());
        }
        if self.expanded {
            return Ok(false);
        }
        self.expanded = true;
        Ok(true)
    }
    pub fn legacy(journey: Journey) -> Self {
        let mut bag = Self::default();
        if journey.introduction_complete() {
            bag.add(Item::TrailToken, 1);
        }
        bag
    }
    pub fn count(&self, item: Item) -> u16 {
        self.stacks
            .iter()
            .filter(|s| s.item == Some(item))
            .fold(0u16, |total, stack| total.saturating_add(stack.count))
    }
    pub fn validate(&self, journey: Journey) -> Result<(), String> {
        if !self.expanded
            && self.stacks[LEGACY_CAPACITY..]
                .iter()
                .any(|s| *s != Stack::default())
        {
            return Err("Legacy inventory contains items beyond its capacity.".into());
        }
        if self.weapon.is_some()
            && self.weapon.is_some_and(|item| {
                (item != Item::TrainingBlade && crate::equipment::definition(item).is_none())
                    || self.count(item) == 0
                    || self.count(item) > weapon_limit(item)
            })
        {
            return Err("Equipped weapon is not owned/valid.".into());
        }
        for slot in crate::loadout::Slot::ALL.into_iter().skip(1) {
            if self.equipped(slot).is_some_and(|i| {
                !self.loadout.enabled()
                    || !crate::loadout::supports_slot(slot, i)
                    || self.count(i) < self.equipped_count(i)
            }) {
                return Err("Equipped armor is not owned/valid.".into());
            }
        }
        for (position, stack) in self.stacks.iter().enumerate() {
            match stack.item {
                None if stack.count == 0 => {}
                Some(item) if (1..=99).contains(&stack.count) => {
                    if (crate::bard_items::song(item).is_some()
                        || crate::bard_items::is_instrument(item))
                        && stack.count != 1
                    {
                        return Err("Bard scrolls and instruments have stack limit1".into());
                    }
                    if matches!(
                        item,
                        Item::EchoDrops | Item::Antidote | Item::EyeDrops | Item::HolyWater
                    ) && stack.count > 12
                    {
                        return Err("Medicine stack exceeds12".into());
                    }
                    if crate::beastmaster_gear::supply(item).is_some_and(|g| stack.count > g.stack)
                        || crate::dragoon_gear::supply(item).is_some_and(|g| stack.count > g.stack)
                        || crate::puppetmaster_gear::supply(item)
                            .is_some_and(|g| stack.count > g.stack)
                        || crate::summoner_gear::supply(item).is_some_and(|g| stack.count > g.stack)
                    {
                        return Err("Pet supply exceeds its authored stack limit".into());
                    }
                    if crate::ranged_gear::definition(item).is_some_and(|g| stack.count > g.stack) {
                        return Err(
                            "Ranged equipment/ammunition exceeds its era stack limit".into()
                        );
                    }
                    // re847: a kept item within its LandSandBoat stack.
                    if item.kept_stack().is_some_and(|n| stack.count > n) {
                        return Err("Item stack exceeds its stack limit".into());
                    }
                    if item.stars_rare() && stack.count != 1 {
                        return Err("This quest item allows only one owned copy".into());
                    }
                    if matches!(
                        item,
                        Item::AncientPapyrus
                            | Item::ExorayMold
                            | Item::BombCoal
                            | Item::DelkfuttKey
                            | Item::QuadavCharm
                            | Item::QuadavAuguryShell
                            | Item::TenshodoInvite
                            | Item::Elixir
                            | Item::FullmetalBullet
                            | Item::JeunoanFlag
                    ) && stack.count != 1
                    {
                        return Err("Delkfutt key is single-owned".into());
                    }
                    if self.stacks[..position]
                        .iter()
                        .any(|old| old.item == Some(item))
                    {
                        return Err("Duplicate inventory stack.".into());
                    }
                    if (crate::equipment::definition(item).is_some()
                        || crate::loadout::definition(item).is_some())
                        && stack.count > weapon_limit(item)
                    {
                        return Err("Starter weapon quantity exceeds supported ownership.".into());
                    }
                    if item == Item::TrainingBlade
                        && (stack.count != 1 || !journey.introduction_complete())
                    {
                        return Err("Invalid training-blade reward.".into());
                    }
                    if item == Item::TrailToken
                        && (stack.count != 1 || !journey.introduction_complete())
                    {
                        return Err("Invalid task-token inventory.".into());
                    }
                    if matches!(
                        item,
                        Item::BlackTigerFang
                            | Item::TigerHide
                            | Item::CrystalBass
                            | Item::YagudoFeather
                            | Item::RockSalt
                            | Item::CoeurlMeat
                            | Item::PlumeDor
                            | Item::GnoleClaw
                            | Item::Deathstone
                            | Item::Angelstone
                            | Item::AdamanIngot
                    ) && stack.count > 12
                    {
                        return Err("Item stack exceeds its twelve-unit limit".into());
                    }
                    // re817: a drop item within its stack (one copy when RARE).
                    if drop_items::drop_item(item)
                        .is_some_and(|d| stack.count > if d.rare { 1 } else { d.stack })
                    {
                        return Err("Item stack exceeds its stack limit".into());
                    }
                    if item == Item::ParanaShield && stack.count > 2 {
                        return Err("Too many mission shields".into());
                    }
                    if matches!(
                        item,
                        Item::AncientPapyrus
                            | Item::ExorayMold
                            | Item::BombCoal
                            | Item::MineGravel
                            | Item::MythrilSand
                            | Item::OrcishAxe
                            | Item::OrcishMailScales
                            | Item::DamselflyWorm
                            | Item::MagickedSkull
                            | Item::CrabApron
                            | Item::CipherSemih
                            | Item::CipherHalver
                            | Item::CipherLionII
                            | Item::CipherZeidII
                            | Item::CipherTenzenII
                            | Item::CipherPrisheII
                            | Item::CipherAbquhbah
                            | Item::CipherNashmeiraII
                            | Item::CipherLilisetteII
                            | Item::CipherRahal
                            | Item::CipherKukki
                            | Item::CipherMakki
                            | Item::CipherOvjang
                            | Item::CipherMnejing
                    ) && stack.count != 1
                    {
                        return Err("Orcish Axe is a single mission item.".into());
                    }
                }
                _ => return Err("Invalid inventory stack/count.".into()),
            }
        }
        Ok(())
    }
    pub fn add(&mut self, item: Item, count: u16) -> bool {
        if item.stars_rare() && (count != 1 || self.count(item) != 0) {
            return false;
        }
        let journey_cap = if let Some(n) = item.kept_stack() {
            n
        } else {
            match item {
                Item::BlackTigerFang
                | Item::TigerHide
                | Item::CrystalBass
                | Item::YagudoFeather
                | Item::RockSalt
                | Item::CoeurlMeat
                | Item::PlumeDor
                | Item::GnoleClaw
                | Item::Deathstone
                | Item::Angelstone
                | Item::EchoDrops
                | Item::Antidote
                | Item::EyeDrops
                | Item::HolyWater => 12,
                Item::AncientPapyrus
                | Item::ExorayMold
                | Item::BombCoal
                | Item::DelkfuttKey
                | Item::MineGravel
                | Item::MythrilSand
                | Item::QuadavCharm
                | Item::QuadavAuguryShell
                | Item::TenshodoInvite
                | Item::CipherSemih
                | Item::CipherHalver
                | Item::CipherLionII
                | Item::CipherZeidII
                | Item::CipherTenzenII
                | Item::CipherPrisheII
                | Item::CipherAbquhbah
                | Item::CipherNashmeiraII
                | Item::CipherLilisetteII
                | Item::CipherRahal
                | Item::CipherKukki
                | Item::CipherMakki
                | Item::CipherOvjang
                | Item::CipherMnejing
                | Item::Elixir
                | Item::FullmetalBullet
                | Item::JeunoanFlag => 1,
                Item::AdamanIngot => 12,
                // re870.
                Item::MolybdenumIngot
                | Item::OrichalcumIngot
                | Item::AngelSkinOrb
                | Item::SquareOfFoulard
                | Item::OxbloodOrb
                | Item::Lilac
                | Item::GoliathWorm
                | Item::IcarusWing => 12,
                Item::RamStaff => 1,
                // re906.
                Item::RepublicanSilverMedal
                | Item::GoblinBelt
                | Item::SuperReraiser
                | Item::FourthStaff
                | Item::AnglersCassoulet
                | Item::VileElixir
                | Item::VileElixirPlusOne => 1,
                Item::ParanaShield => 2,
                // Rhapsodies of Vana'diel's Set Free items (item_basic
                // stackSize).
                Item::BeePollen | Item::MandraDewdrop => 12,
                // re817: a drop item's LandSandBoat stack (one copy when RARE).
                _ => drop_items::drop_item(item).map_or(99, |d| if d.rare { 1 } else { d.stack }),
            }
        };
        if self.count(item).saturating_add(count) > journey_cap {
            return false;
        }
        let bard_single =
            crate::bard_items::song(item).is_some() || crate::bard_items::is_instrument(item);
        let cap = if bard_single {
            1
        } else if let Some(supply) = crate::puppetmaster_gear::supply(item) {
            supply.stack
        } else if let Some(supply) = crate::summoner_gear::supply(item) {
            supply.stack
        } else if let Some(supply) = crate::beastmaster_gear::supply(item) {
            supply.stack
        } else if let Some(supply) = crate::dragoon_gear::supply(item) {
            supply.stack
        } else if let Some(gear) = crate::ranged_gear::definition(item) {
            gear.stack
        } else if crate::equipment::definition(item).is_some()
            || crate::loadout::definition(item).is_some()
        {
            if item == Item::BronzeSword
                || crate::stat_gear::definition(item).is_some()
                || crate::gear_extensions::paired(item)
            {
                2
            } else {
                1
            }
        } else {
            match item {
                Item::TrailToken
                | Item::TrainingBlade
                | Item::OrcishAxe
                | Item::OrcishMailScales
                | Item::DamselflyWorm
                | Item::MagickedSkull
                | Item::CrabApron => 1,
                _ => 99,
            }
        };
        if count == 0 || self.count(item).checked_add(count).is_none_or(|n| n > cap) {
            return false;
        }
        // Prefer the existing stack, even if an earlier empty slot exists.
        if let Some(existing) = self.stacks.iter_mut().find(|s| s.item == Some(item)) {
            existing.count += count;
            return true;
        }
        let capacity = self.capacity();
        let Some(stack) = self.stacks[..capacity]
            .iter_mut()
            .find(|s| s.item.is_none())
        else {
            return false;
        };
        *stack = Stack {
            item: Some(item),
            count,
        };
        true
    }
    /// Narrow paid-projectile transaction. Generic remove continues to protect
    /// equipped items; the final consumed Ammo unit clears only that slot.
    pub(crate) fn pay_projectile(&mut self, item: Item) -> Result<(), String> {
        use crate::{loadout::Slot, ranged_gear::Kind};
        let gear = crate::ranged_gear::definition(item).ok_or("Unsupported projectile")?;
        if !matches!(
            gear.kind,
            Kind::Arrow | Kind::Bolt | Kind::Bullet | Kind::Thrown
        ) || self.equipped(Slot::Ammo) != Some(item)
            || self.count(item) == 0
        {
            return Err("Equip an owned consumable projectile before firing".into());
        }
        let mut next = *self;
        if next.count(item) == 1 {
            next.loadout.set(Slot::Ammo, None);
        }
        if !next.remove(item, 1) {
            return Err("Projectile payment refused".into());
        }
        *self = next;
        Ok(())
    }
    /// Atomic classified supply payment; the last owned dose clears only Ammo.
    pub fn consume_equipped_ammo(&mut self, item: Item) -> bool {
        use crate::loadout::Slot;
        if (crate::beastmaster_gear::supply(item).is_none()
            && crate::dragoon_gear::supply(item).is_none()
            && crate::puppetmaster_gear::oil(item).is_none())
            || self.equipped(Slot::Ammo) != Some(item)
            || self.count(item) == 0
        {
            return false;
        }
        let mut next = *self;
        if next.count(item) == 1 {
            next.loadout.set(Slot::Ammo, None);
        }
        if !next.remove(item, 1) {
            return false;
        }
        *self = next;
        true
    }
    pub fn remove(&mut self, item: Item, count: u16) -> bool {
        if self.count(item).saturating_sub(count) < self.equipped_count(item) {
            return false;
        }
        let Some(stack) = self.stacks.iter_mut().find(|s| s.item == Some(item)) else {
            return false;
        };
        if count == 0 || stack.count < count {
            return false;
        }
        stack.count -= count;
        if stack.count == 0 {
            *stack = Stack::default();
        }
        true
    }
    pub fn exchange(&mut self) -> bool {
        let mut next = *self;
        if !next.remove(Item::TrailToken, 1)
            || !next.add(Item::TrainingSalve, 2)
            || !next.add(Item::TrainingBlade, 1)
        {
            return false;
        }
        *self = next;
        true
    }
    pub fn toggle_weapon(&mut self) -> bool {
        if self.weapon.is_some() {
            self.weapon = None;
            true
        } else if self.count(Item::TrainingBlade) == 1 {
            self.weapon = Some(Item::TrainingBlade);
            true
        } else {
            false
        }
    }
    pub fn requires_upgrade_format(&self) -> bool {
        self.count(Item::AshStaff) != 0 || self.weapon == Some(Item::AshStaff)
    }
    pub fn requires_material_format(&self) -> bool {
        self.count(Item::YagudoFeather) != 0
            || self.count(Item::RockSalt) != 0
            || self.count(Item::BatFang) != 0
            || self.count(Item::BatWing) != 0
            || self.count(Item::BombAsh) != 0
            || self.count(Item::InsectWing) != 0
            || self.count(Item::LizardSkin) != 0
            || self.count(Item::LizardTail) != 0
            || self.count(Item::AnimalGlue) != 0
            || self.requires_rabbit_format()
    }
    pub fn requires_rabbit_format(&self) -> bool {
        self.count(Item::RabbitHide) != 0 || self.count(Item::BombAsh) != 0
    }
    pub fn requires_hand_to_hand_format(&self) -> bool {
        self.stacks
            .iter()
            .any(|s| s.item.is_some_and(crate::midgame::is_hand_to_hand))
            || self.weapon.is_some_and(crate::midgame::is_hand_to_hand)
    }
    pub fn requires_equipment_format(&self) -> bool {
        self.stacks.iter().any(|s| {
            s.item.is_some_and(|i| {
                crate::equipment::definition(i).is_some()
                    || crate::bard_items::is_instrument(i)
                    || crate::bard_items::is_artifact(i)
            })
        }) || self
            .weapon
            .is_some_and(|i| crate::equipment::definition(i).is_some())
    }
    /// Ownership and job/level gates apply before publishing the equipped item.
    pub fn equip(&mut self, item: Option<Item>, career: crate::jobs::Career) -> bool {
        if item == self.weapon {
            return false;
        }
        if item.is_some_and(|i| {
            self.count(i) == 0
                || self.count(i) > weapon_limit(i)
                || !crate::equipment::allowed(career, i)
        }) {
            return false;
        }
        self.weapon = item;
        self.reconcile_loadout(career);
        true
    }
    pub fn toggle_career_weapon(&mut self, career: crate::jobs::Career) -> bool {
        if self.weapon.is_some() {
            return self.equip(None, career);
        }
        let item = self
            .stacks
            .iter()
            .filter_map(|s| s.item)
            .find(|i| {
                crate::equipment::definition(*i).is_some() && crate::equipment::allowed(career, *i)
            })
            .or_else(|| {
                (self.count(Item::TrainingBlade) == 1
                    && crate::equipment::allowed(career, Item::TrainingBlade))
                .then_some(Item::TrainingBlade)
            });
        item.is_some() && self.equip(item, career)
    }
    pub fn strike_damage(&self) -> u16 {
        if self.weapon == Some(Item::TrainingBlade) {
            25
        } else {
            20
        }
    }
    pub fn requires_real_spell_format(&self) -> bool {
        self.stacks
            .iter()
            .any(|s| s.item.is_some_and(|i| i.real_scroll().is_some()))
    }
    /// Consume exactly one verified scroll and publish knowledge/bag together.
    /// Lifecycle, movement and interaction gates belong to the authority caller.
    pub fn learn_real_scroll(
        &mut self,
        career: &mut crate::jobs::Career,
        scroll: crate::spellbook::Scroll,
        journey: Journey,
    ) -> Result<bool, String> {
        self.validate(journey)?;
        career.validate(crate::job_content::rules_for(*career)?)?;
        if !career.real_spells_enabled() {
            return Ok(false);
        }
        let item = scroll.item();
        if self.count(item) == 0 {
            return Ok(false);
        }
        let mut next_bag = *self;
        let mut next_career = *career;
        let key = crate::jobs::SpellId::new(scroll.spell() as u16)?;
        if !next_career.learn(key, crate::job_content::rules_for(next_career)?)?
            || !next_bag.remove(item, 1)
        {
            return Ok(false);
        }
        *self = next_bag;
        *career = next_career;
        Ok(true)
    }
    pub fn requires_career_format(&self) -> bool {
        self.count(Item::HealingPrimer) > 0 || self.count(Item::ElementalPrimer) > 0
    }
    /// re846: the bag as the builds before re846 read it (every
    /// [`Item::kept_beside`] stack emptied in place) and those stacks as
    /// `(slot, item, count)`, slot order.
    /// re847: an equipped kept item leaves its equipment slot too (the
    /// equipment record is read by the older builds as well):
    /// [`Self::beside_equipped`] lists them; a kept main weapon leaves the
    /// main hand ([`Self::beside_weapon`]).
    pub fn split_beside(self) -> (Self, Vec<(u8, Item, u16)>) {
        let mut bag = self;
        let mut kept = Vec::new();
        for (slot, stack) in bag.stacks.iter_mut().enumerate() {
            if let Some(item) = stack.item.filter(|i| i.kept_beside()) {
                kept.push((slot as u8, item, stack.count));
                *stack = Stack::default();
            }
        }
        for slot in crate::loadout::Slot::ALL.into_iter().skip(1) {
            if bag.loadout.get(slot).is_some_and(Item::kept_beside) {
                bag.loadout.set(slot, None);
            }
        }
        if bag.weapon.is_some_and(Item::kept_beside) {
            bag.weapon = None;
        }
        (bag, kept)
    }
    /// The kept weapon held in the main hand, if any.
    pub fn beside_weapon(&self) -> Option<Item> {
        self.weapon.filter(|i| i.kept_beside())
    }
    /// Put the kept weapon [`Self::beside_weapon`] named back in the main
    /// hand: only when the bag holds it, the hand is empty, the career may
    /// wield it and the bag stays valid. Returns whether it was.
    pub fn restore_beside_weapon(
        &mut self,
        item: Item,
        career: crate::jobs::Career,
        journey: Journey,
    ) -> bool {
        let mut bag = *self;
        if !item.kept_beside() || bag.weapon.is_some() || !bag.equip(Some(item), career) {
            return false;
        }
        if bag.validate(journey).is_err() || bag.loadout.validate(bag, career).is_err() {
            return false;
        }
        *self = bag;
        true
    }
    /// re847: the equipment slots holding a kept item, `(slot, item)`.
    pub fn beside_equipped(&self) -> Vec<(crate::loadout::Slot, Item)> {
        crate::loadout::Slot::ALL
            .into_iter()
            .skip(1)
            .filter_map(|slot| {
                self.loadout
                    .get(slot)
                    .filter(|i| i.kept_beside())
                    .map(|i| (slot, i))
            })
            .collect()
    }
    /// re846: put back what [`Self::split_beside`] took (each stack in its
    /// own slot when that slot is free, else the first free slot; an item
    /// already held or past its cap is skipped). The bag changes only when
    /// the result is valid; returns the stacks placed.
    pub fn merge_beside(&mut self, kept: &[(u8, Item, u16)], journey: Journey) -> usize {
        let mut next = *self;
        let mut placed = 0;
        for &(slot, item, count) in kept {
            if !item.kept_beside() || count == 0 || next.count(item) != 0 {
                continue;
            }
            let capacity = next.capacity();
            let at = usize::from(slot);
            let index = if at < capacity && next.stacks[at].item.is_none() {
                Some(at)
            } else {
                next.stacks[..capacity]
                    .iter()
                    .position(|s| s.item.is_none())
            };
            let Some(index) = index else {
                continue;
            };
            let mut trial = next;
            trial.stacks[index] = Stack {
                item: Some(item),
                count,
            };
            if trial.validate(journey).is_ok() {
                next = trial;
                placed += 1;
            }
        }
        *self = next;
        placed
    }
    /// Frozen prefix used by all save versions. Expanded records must also
    /// carry encode_extension; encode() returns both for standalone bag records.
    pub fn encode_prefix(self) -> [u8; LEGACY_RECORD_SIZE] {
        let mut bytes = [0; LEGACY_RECORD_SIZE];
        for (stack, chunk) in self.stacks.iter().zip(bytes.as_chunks_mut::<8>().0) {
            chunk[..4].copy_from_slice(&stack.item.map_or(0, |i| i as u32).to_le_bytes());
            chunk[4..].copy_from_slice(&u32::from(stack.count).to_le_bytes());
        }
        bytes
    }
    pub fn encode_extension(self) -> [u8; EXTENSION_SIZE] {
        let mut bytes = [0; EXTENSION_SIZE];
        if self.expanded {
            bytes[..4].copy_from_slice(b"BAG1");
            bytes[4..8].copy_from_slice(&1u32.to_le_bytes());
            for (stack, row) in self.stacks[LEGACY_CAPACITY..]
                .iter()
                .zip(bytes[8..].as_chunks_mut::<8>().0)
            {
                row[..4].copy_from_slice(&stack.item.map_or(0, |i| i as u32).to_le_bytes());
                row[4..].copy_from_slice(&u32::from(stack.count).to_le_bytes());
            }
        }
        bytes
    }
    pub fn encode(self) -> Vec<u8> {
        let mut bytes = self.encode_prefix().to_vec();
        if self.expanded {
            bytes.extend(self.encode_extension());
        }
        if self.loadout.enabled() {
            bytes.extend(self.loadout.encode());
        }
        bytes
    }
    /// Unknown revisions and noncanonical tails are recoverable errors. Build
    /// the full candidate before validation, including cross-prefix duplicates.
    pub fn restore_extension(&mut self, bytes: &[u8], journey: Journey) -> Result<(), String> {
        if bytes.len() != EXTENSION_SIZE {
            return Err("Invalid inventory extension size.".into());
        }
        if bytes.iter().all(|b| *b == 0) {
            return self.validate(journey);
        }
        if &bytes[..4] != b"BAG1" || bytes[4..8] != 1u32.to_le_bytes() {
            return Err("Unknown inventory revision; retain the original save.".into());
        }
        let mut candidate = *self;
        candidate.expanded = true;
        Self::decode_rows(&mut candidate.stacks[LEGACY_CAPACITY..], &bytes[8..])?;
        candidate.validate(journey)?;
        *self = candidate;
        Ok(())
    }
    fn decode_rows(stacks: &mut [Stack], bytes: &[u8]) -> Result<(), String> {
        for (stack, chunk) in stacks.iter_mut().zip(bytes.as_chunks::<8>().0) {
            let id = u32::from_le_bytes(chunk[..4].try_into().unwrap());
            stack.item = if id == 0 {
                None
            } else {
                Some(Item::decode(id)?)
            };
            stack.count = u16::try_from(u32::from_le_bytes(chunk[4..].try_into().unwrap()))
                .map_err(|_| "Inventory count overflow.")?;
        }
        Ok(())
    }
    pub fn decode(bytes: &[u8], journey: Journey) -> Result<Self, String> {
        if ![
            LEGACY_RECORD_SIZE,
            LEGACY_RECORD_SIZE + EXTENSION_SIZE,
            LEGACY_RECORD_SIZE + EXTENSION_SIZE + crate::loadout::RECORD_SIZE,
        ]
        .contains(&bytes.len())
        {
            return Err("Invalid inventory size.".into());
        }
        let mut bag = Self {
            stacks: [Stack::default(); CAPACITY],
            weapon: None,
            expanded: false,
            loadout: Default::default(),
        };
        Self::decode_rows(
            &mut bag.stacks[..LEGACY_CAPACITY],
            &bytes[..LEGACY_RECORD_SIZE],
        )?;
        if bytes.len() > LEGACY_RECORD_SIZE {
            bag.restore_extension(
                &bytes[LEGACY_RECORD_SIZE..LEGACY_RECORD_SIZE + EXTENSION_SIZE],
                journey,
            )?;
        }
        if bytes.len() > LEGACY_RECORD_SIZE + EXTENSION_SIZE {
            bag.loadout =
                crate::loadout::Loadout::decode(&bytes[LEGACY_RECORD_SIZE + EXTENSION_SIZE..])?;
        }
        bag.validate(journey)?;
        Ok(bag)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn campaign() -> crate::jobs::Career {
        crate::jobs::Career::start_campaign(
            crate::jobs::Job::Warrior,
            crate::campaign::Campaign::SanDoria,
        )
        .unwrap()
    }
    #[test]
    fn ranged_payment_clears_only_last_ammo_and_failed_debits_are_atomic() {
        use crate::loadout::Slot;
        let career = campaign();
        let mut bag = Bag::default();
        bag.enable_loadout(career, Journey::Available).unwrap();
        assert!(bag.add(Item::Shortbow, 1));
        assert!(bag.add(Item::StoneArrow, 2));
        assert!(bag.add(Item::OnionSword, 1));
        assert!(bag.equip_slot(Slot::Main, Some(Item::OnionSword), career));
        assert!(bag.equip_slot(Slot::Range, Some(Item::Shortbow), career));
        assert!(bag.equip_slot(Slot::Ammo, Some(Item::StoneArrow), career));
        let before = bag;
        assert!(bag.pay_projectile(Item::Shortbow).is_err());
        assert!(bag.pay_projectile(Item::BronzeBolt).is_err());
        assert_eq!(bag, before);
        bag.pay_projectile(Item::StoneArrow).unwrap();
        assert_eq!(bag.count(Item::StoneArrow), 1);
        assert_eq!(bag.equipped(Slot::Ammo), Some(Item::StoneArrow));
        assert!(!bag.remove(Item::StoneArrow, 1)); // Generic removal still protects it.
        bag.pay_projectile(Item::StoneArrow).unwrap();
        assert_eq!(bag.count(Item::StoneArrow), 0);
        assert_eq!(bag.equipped(Slot::Ammo), None);
        assert_eq!(bag.equipped(Slot::Range), before.equipped(Slot::Range));
        assert_eq!(bag.equipped(Slot::Main), before.equipped(Slot::Main));
        let paid = bag;
        assert!(bag.pay_projectile(Item::StoneArrow).is_err());
        assert_eq!(bag, paid);
        bag.validate(Journey::Available).unwrap();
        bag.loadout.validate(bag, career).unwrap();
    }
    #[test]
    fn ranged_era_stack_caps_and_main_job_equipment_restrictions() {
        use crate::loadout::Slot;
        let mut bag = Bag::default();
        let warrior = campaign();
        bag.enable_loadout(warrior, Journey::Available).unwrap();
        assert!(bag.add(Item::Pebble, 12));
        assert!(!bag.add(Item::Pebble, 1));
        assert!(bag.add(Item::StoneArrow, 99));
        assert!(!bag.add(Item::StoneArrow, 1));
        assert!(bag.add(Item::Shortbow, 1));
        assert!(!bag.add(Item::Shortbow, 1));
        assert!(bag.equip_slot(Slot::Range, Some(Item::Shortbow), warrior));
        assert!(bag.equip_slot(Slot::Ammo, Some(Item::Pebble), warrior));
        // Individual slots admit owned equipment; firing enforces typed pairing.
        assert!(crate::ranged_gear::shot(
            bag.equipped(Slot::Range),
            bag.equipped(Slot::Ammo),
            warrior
        )
        .is_err());
        let mage = crate::jobs::Career::start_campaign(
            crate::jobs::Job::WhiteMage,
            crate::campaign::Campaign::SanDoria,
        )
        .unwrap();
        assert!(!crate::loadout::allowed(mage, Slot::Range, Item::Shortbow));
        assert!(crate::loadout::allowed(mage, Slot::Ammo, Item::Pebble));
        assert!(!crate::loadout::allowed(
            warrior,
            Slot::Main,
            Item::Shortbow
        ));
        let mut forged = bag;
        let stack = forged
            .stacks
            .iter_mut()
            .find(|s| s.item == Some(Item::Pebble))
            .unwrap();
        stack.count = 13;
        assert!(forged.validate(Journey::Available).is_err());
    }
    #[test]
    fn expansion_preserves_legacy_bytes_and_owns_thirty_bounded_slots() {
        let journey = Journey::ForestCleared;
        let mut bag = Bag::default();
        let initial = bag;
        assert!(bag.expand(crate::jobs::Career::default(), journey).is_err());
        assert_eq!(bag, initial);
        let items: Vec<_> = (1..23040)
            .filter_map(|id| Item::decode(id).ok())
            .filter(|i| crate::loadout::definition(*i).is_none())
            .take(30)
            .collect();
        for item in items
            .iter()
            .copied()
            .filter(|i| *i != Item::TrainingSalve)
            .take(7)
        {
            assert!(bag.add(item, 1));
        }
        let bytes = bag.encode();
        assert_eq!(bytes.len(), LEGACY_RECORD_SIZE);
        assert_eq!(bag.capacity(), 8);
        let ninth = items.iter().copied().find(|i| bag.count(*i) == 0).unwrap();
        let full = bag;
        assert!(!bag.add(ninth, 1));
        assert_eq!(bag, full);
        assert!(bag.expand(campaign(), journey).unwrap());
        assert_eq!(bag.encode_prefix().as_slice(), bytes);
        assert!(!bag.expand(campaign(), journey).unwrap());
        for item in items.iter().copied().filter(|i| *i != Item::TrainingSalve) {
            if bag.count(item) == 0 {
                assert!(bag.add(item, 1));
            }
        }
        assert_eq!(bag.used(), 30);
        bag.validate(journey).unwrap();
        assert_eq!(Bag::decode(&bag.encode(), journey).unwrap(), bag);
        let extra = (1..23040)
            .filter_map(|id| Item::decode(id).ok())
            .find(|i| bag.count(*i) == 0)
            .unwrap();
        let full = bag;
        assert!(!bag.add(extra, 1));
        assert_eq!(bag, full);
        let last = bag.stacks[29].item.unwrap();
        assert!(bag.remove(last, 1));
        assert!(bag.add(extra, 1));
        assert_eq!(bag.stacks[29].item, Some(extra));
        let mut legacy = initial;
        legacy.stacks[29] = bag.stacks[29];
        assert!(legacy.validate(journey).is_err());
    }
    #[test]
    fn extended_codec_rejects_unknown_revisions_tail_duplicates_and_overflow_atomically() {
        let mut bag = Bag::default();
        bag.expand(campaign(), Journey::Available).unwrap();
        bag.stacks[29] = Stack {
            item: Some(Item::OnionSword),
            count: 1,
        };
        let bytes = bag.encode();
        assert_eq!(Bag::decode(&bytes, Journey::Available).unwrap(), bag);
        for change in 0..4 {
            let mut bad = bytes.clone();
            match change {
                0 => bad[LEGACY_RECORD_SIZE + 4] = 2,
                1 => {
                    let prefix = bad[..8].to_vec();
                    bad[LEGACY_RECORD_SIZE + 8..LEGACY_RECORD_SIZE + 16].copy_from_slice(&prefix);
                }
                2 => bad[LEGACY_RECORD_SIZE + 8..LEGACY_RECORD_SIZE + 12]
                    .copy_from_slice(&999999u32.to_le_bytes()),
                _ => bad[LEGACY_RECORD_SIZE + 12..LEGACY_RECORD_SIZE + 16]
                    .copy_from_slice(&u32::MAX.to_le_bytes()),
            }
            assert!(Bag::decode(&bad, Journey::Available).is_err());
            let before = bag;
            assert!(bag
                .restore_extension(&bad[LEGACY_RECORD_SIZE..], Journey::Available)
                .is_err());
            assert_eq!(bag, before);
        }
        bag.weapon = Some(Item::OnionSword);
        assert!(!bag.remove(Item::OnionSword, 1));
        assert!(bag.equip(None, campaign()));
        assert!(bag.remove(Item::OnionSword, 1));
    }
    #[test]
    fn owned_valkurm_material_items_roundtrip_and_require_material_policy() {
        let mut bag = Bag::default();
        for (id, item) in [
            (846, Item::InsectWing),
            (852, Item::LizardSkin),
            (926, Item::LizardTail),
            (937, Item::AnimalGlue),
        ] {
            assert_eq!(Item::decode(id).unwrap(), item);
            assert!(bag.add(item, 1));
        }
        assert!(bag.requires_material_format());
        assert_eq!(Bag::decode(&bag.encode(), Journey::Available).unwrap(), bag);
    }

    #[test]
    fn real_scroll_learning_is_owned_eligible_atomic_and_namespace_separate() {
        use crate::{
            jobs::{Career, Job},
            spellbook::Scroll,
        };
        let journey = Journey::Available;
        let mut bag = Bag::default();
        let mut career = Career::start_real(Job::RedMage).unwrap();
        assert!(bag.add(Item::HealingPrimer, 1));
        let before = (bag, career);
        assert!(!bag
            .learn_real_scroll(&mut career, Scroll::Cure, journey)
            .unwrap());
        assert_eq!((bag, career), before);
        assert!(bag.add(Item::CureScroll, 2));
        assert!(bag.add(Item::StoneScroll, 1));
        let before = (bag, career);
        assert!(!bag
            .learn_real_scroll(&mut career, Scroll::Cure, journey)
            .unwrap());
        assert_eq!((bag, career), before);
        let rules = crate::job_content::real_spell_rules().unwrap();
        career.award(250, rules).unwrap();
        assert!(bag
            .learn_real_scroll(&mut career, Scroll::Cure, journey)
            .unwrap());
        assert_eq!(bag.count(Item::CureScroll), 1);
        assert_eq!(bag.count(Item::HealingPrimer), 1);
        let before = (bag, career);
        assert!(!bag
            .learn_real_scroll(&mut career, Scroll::Cure, journey)
            .unwrap());
        assert!(!bag
            .learn_real_scroll(&mut career, Scroll::Stone, journey)
            .unwrap());
        assert_eq!((bag, career), before);
        career.award(250, rules).unwrap();
        assert!(bag
            .learn_real_scroll(&mut career, Scroll::Stone, journey)
            .unwrap());
        assert_eq!(bag.count(Item::StoneScroll), 0);
        assert!(career.knows(crate::jobs::SpellId::new(159).unwrap()));
        assert_eq!(Bag::decode(&bag.encode(), journey).unwrap(), bag);
        let mut bad = bag;
        bad.stacks[7] = bad.stacks[2];
        assert!(bad.validate(journey).is_err());
        bad = bag;
        bad.weapon = Some(Item::CureScroll);
        let before = (bad, career);
        assert!(bad
            .learn_real_scroll(&mut career, Scroll::Stone, journey)
            .is_err());
        assert_eq!((bad, career), before);
        let mut old = Career::start(Job::WhiteMage, crate::job_content::prototype().unwrap());
        let before = (bag, old);
        assert!(!bag
            .learn_real_scroll(&mut old, Scroll::Cure, journey)
            .unwrap());
        assert_eq!((bag, old), before);
    }

    #[test]
    fn scroll_stacks_are_bounded_canonical_and_not_equippable() {
        let mut bag = Bag::default();
        for item in [
            Item::HealingPrimer,
            Item::ElementalPrimer,
            Item::CureScroll,
            Item::StoneScroll,
        ] {
            assert!(bag.add(item, 99));
            let full = bag;
            assert!(!bag.add(item, 1));
            assert_eq!(bag, full);
            assert_eq!(Bag::decode(&bag.encode(), Journey::Available).unwrap(), bag);
            bag.weapon = Some(item);
            assert!(bag.validate(Journey::Available).is_err());
            bag.weapon = None;
            assert!(bag.remove(item, 99));
            assert_eq!(bag.count(item), 0);
        }
        let mut bad = bag.encode();
        bad[..4].copy_from_slice(&6u32.to_le_bytes());
        bad[4..8].copy_from_slice(&1u32.to_le_bytes());
        assert!(Bag::decode(&bad, Journey::Available).is_err());
    }

    #[test]
    fn bounded_stacks_transactional_trade_and_canonical_decode() {
        let mut bag = Bag::legacy(Journey::Complete);
        assert_eq!(bag.count(Item::TrailToken), 1);
        assert!(bag.exchange());
        assert_eq!(bag.count(Item::TrainingSalve), 5);
        let copy = bag;
        assert!(!bag.exchange());
        assert_eq!(bag, copy);
        assert_eq!(Bag::decode(&bag.encode(), Journey::Complete).unwrap(), bag);
        assert!(!bag.add(Item::TrainingSalve, 95));
        bag.add(Item::TrailToken, 1);
        bag.add(Item::TrainingSalve, 94);
        let full = bag;
        assert!(!bag.exchange());
        assert_eq!(bag, full);
        let mut bad = bag.encode();
        bad[4..8].copy_from_slice(&100u32.to_le_bytes());
        assert!(Bag::decode(&bad, Journey::Complete).is_err());
        assert!(Bag::legacy(Journey::Complete)
            .validate(Journey::Available)
            .is_err());
        let mut bad = Bag::default().encode();
        let duplicate: [u8; 8] = bad[..8].try_into().unwrap();
        bad[8..16].copy_from_slice(&duplicate);
        assert!(Bag::decode(&bad, Journey::Available).is_err());
    }
}
