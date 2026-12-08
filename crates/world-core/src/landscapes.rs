//! Independently verified owned landscape identities, separate from NPC names.
//! Entity-name rows identify a population, not the landscape DAT. See provenance.
use crate::area::Definition;

#[derive(Clone, Copy, Debug)]
pub struct Landscape {
    pub area: u16,
    pub scene: u64,
    pub source: &'static str,
}
pub const VERIFIED: [Landscape; 235] = [
    Landscape {
        area: 80,
        scene: 0x102861f8f31e73ca,
        source: "ROM5/0/0.DAT",
    },
    Landscape {
        area: 82,
        scene: 0x6c2b539d0175829a,
        source: "ROM5/0/2.DAT",
    },
    Landscape {
        area: 90,
        scene: 0x133dc966cca2348f,
        source: "ROM5/0/10.DAT",
    },
    Landscape {
        area: 97,
        scene: 0xdf3bfd77a8484736,
        source: "ROM5/0/17.DAT",
    },
    Landscape {
        area: 208,
        scene: 0x4573d0275e174fe5,
        source: "ROM2/12/120.DAT",
    },
    Landscape {
        area: 159,
        scene: 0xfcd4da5f7e9ee3ec,
        source: "ROM2/0/10.DAT",
    },
    Landscape {
        area: 250,
        scene: 0x801b308e3376f92b,
        source: "ROM2/0/25.DAT",
    },
    Landscape {
        area: 123,
        scene: 0x9f415bf6bd030ef9,
        source: "ROM2/0/4.DAT",
    },
    Landscape {
        area: 124,
        scene: 0xbb3e532dd5cd2cbb,
        source: "ROM2/0/5.DAT",
    },
    Landscape {
        area: 174,
        scene: 0xdf22ada5737fe3f7,
        source: "ROM2/0/14.DAT",
    },
    Landscape {
        area: 113,
        scene: 0x00c332c8807e0d77,
        source: "ROM2/0/0.DAT",
    },
    Landscape {
        area: 128,
        scene: 0x6f1bc5d7eb99c23a,
        source: "ROM2/0/7.DAT",
    },
    Landscape {
        area: 167,
        scene: 0x2071f8221c0843b4,
        source: "ROM/0/108.DAT",
    },
    Landscape {
        area: 139,
        scene: 0x252b522bafc04686,
        source: "ROM/1/6.DAT",
    },
    Landscape {
        area: 141,
        scene: 0xcfd473ec62061a0d,
        source: "ROM/1/7.DAT",
    },
    Landscape {
        area: 142,
        scene: 0x73c0718eab8b4676,
        source: "ROM/1/8.DAT",
    },
    Landscape {
        area: 172,
        scene: 0x3f10e1c170026209,
        source: "ROM/1/11.DAT",
    },
    Landscape {
        area: 173,
        scene: 0x60e8270e1e1b2b82,
        source: "ROM2/0/13.DAT",
    },
    Landscape {
        area: 114,
        scene: 0x873dd61f09a8cfc1,
        source: "ROM2/0/1.DAT",
    },
    Landscape {
        area: 125,
        scene: 0xa9ba97063f31e164,
        source: "ROM2/0/6.DAT",
    },
    Landscape {
        area: 232,
        scene: 0x556498529daeacb1,
        source: "ROM/0/113.DAT",
    },
    Landscape {
        area: 234,
        scene: 0xb719ea50f241525e,
        source: "ROM/1/34.DAT",
    },
    Landscape {
        area: 249,
        scene: 0x4b6046c4af630ef5,
        source: "ROM/1/44.DAT",
    },
    Landscape {
        area: 118,
        scene: 0x80053aa18a0611f2,
        source: "ROM/0/71.DAT",
    },
    Landscape {
        area: 195,
        scene: 0xddaa769f855aea7a,
        source: "ROM/0/77.DAT",
    },
    Landscape {
        area: 197,
        scene: 0x6a011facbf0a8302,
        source: "ROM/0/76.DAT",
    },
    Landscape {
        area: 200,
        scene: 0xdf52c41f8cc480f4,
        source: "ROM/1/17.DAT",
    },
    Landscape {
        area: 112,
        scene: 0x437e817dc1e85fd4,
        source: "ROM/0/57.DAT",
    },
    Landscape {
        area: 161,
        scene: 0xa53d8dc40d16c5ce,
        source: "ROM/0/60.DAT",
    },
    Landscape {
        area: 162,
        scene: 0x274d398973d8dfb2,
        source: "ROM/0/73.DAT",
    },
    Landscape {
        area: 165,
        scene: 0x26b5c1741d6a90be,
        source: "ROM/0/74.DAT",
    },
    Landscape {
        area: 166,
        scene: 0x13e8808e6d7c751e,
        source: "ROM/1/10.DAT",
    },
    Landscape {
        area: 111,
        scene: 0x881614c45baf2645,
        source: "ROM/0/72.DAT",
    },
    Landscape {
        area: 204,
        scene: 0xbc63a66ff9af8d4f,
        source: "ROM/1/18.DAT",
    },
    Landscape {
        area: 206,
        scene: 0x0a378f9139dca421,
        source: "ROM/1/19.DAT",
    },
    Landscape {
        area: 147,
        scene: 0x1df35773f15687bf,
        source: "ROM/0/61.DAT",
    },
    Landscape {
        area: 148,
        scene: 0x23340e3d1e2ffa4f,
        source: "ROM/0/62.DAT",
    },
    Landscape {
        area: 150,
        scene: 0xfb88881357052adf,
        source: "ROM/0/100.DAT",
    },
    Landscape {
        area: 151,
        scene: 0xa8ab6ab86e29b4c2,
        source: "ROM/0/63.DAT",
    },
    Landscape {
        area: 152,
        scene: 0x5342757e367e5f73,
        source: "ROM/0/64.DAT",
    },
    Landscape {
        area: 243,
        scene: 0x6939162fc69bc198,
        source: "ROM/1/39.DAT",
    },
    Landscape {
        area: 184,
        scene: 0x9eb3f377f2980432,
        source: "ROM/1/13.DAT",
    },
    Landscape {
        area: 157,
        scene: 0xad294b53e22c3eeb,
        source: "ROM/0/56.DAT",
    },
    Landscape {
        area: 158,
        scene: 0x8e6ea40c46459e62,
        source: "ROM/1/9.DAT",
    },
    Landscape {
        area: 238,
        scene: 0x3ac6b9183c1a0c75,
        source: "ROM/0/78.DAT",
    },
    Landscape {
        area: 240,
        scene: 0x6fe162ddb570a3c9,
        source: "ROM/0/80.DAT",
    },
    Landscape {
        area: 105,
        scene: 0xa091a9722cc49366,
        source: "ROM/0/122.DAT",
    },
    Landscape {
        area: 106,
        scene: 0xf6b251d1d185ee08,
        source: "ROM/0/123.DAT",
    },
    Landscape {
        area: 107,
        scene: 0x383e4d258d71074b,
        source: "ROM/0/124.DAT",
    },
    Landscape {
        area: 108,
        scene: 0xc96bf09b213c4370,
        source: "ROM/0/90.DAT",
    },
    Landscape {
        area: 109,
        scene: 0x36857455dd9d9b7f,
        source: "ROM/0/125.DAT",
    },
    Landscape {
        area: 110,
        scene: 0xb9c5bff5e3549c3f,
        source: "ROM/0/126.DAT",
    },
    Landscape {
        area: 115,
        scene: 0x2a5e43a10318d4b0,
        source: "ROM/0/127.DAT",
    },
    Landscape {
        area: 116,
        scene: 0x280b6c8f44184ac5,
        source: "ROM/1/0.DAT",
    },
    Landscape {
        area: 117,
        scene: 0x9985c86aab59fa57,
        source: "ROM/1/1.DAT",
    },
    Landscape {
        area: 119,
        scene: 0xdb606760aaa4ce4f,
        source: "ROM/0/101.DAT",
    },
    Landscape {
        area: 120,
        scene: 0x4ffba83dca0aae73,
        source: "ROM/1/2.DAT",
    },
    Landscape {
        area: 126,
        scene: 0xd7aceceaf2bda572,
        source: "ROM/0/58.DAT",
    },
    Landscape {
        area: 235,
        scene: 0xe1a49c5ea96709b8,
        source: "ROM/1/35.DAT",
    },
    Landscape {
        area: 236,
        scene: 0x661a45b82e2cbb74,
        source: "ROM/1/36.DAT",
    },
    Landscape {
        area: 239,
        scene: 0x3452d978469f9ab1,
        source: "ROM/0/79.DAT",
    },
    Landscape {
        area: 244,
        scene: 0x111d066161cdef72,
        source: "ROM/1/40.DAT",
    },
    Landscape {
        area: 245,
        scene: 0x2a9eea5c12d29aea,
        source: "ROM/1/41.DAT",
    },
    Landscape {
        area: 246,
        scene: 0xc89eb4d32409a24a,
        source: "ROM/1/42.DAT",
    },
    Landscape {
        area: 233,
        scene: 0x0d12fc6a4be1b29e,
        source: "ROM/1/33.DAT",
    },
    Landscape {
        area: 237,
        scene: 0x3746dc82fd448003,
        source: "ROM/1/37.DAT",
    },
    Landscape {
        area: 241,
        scene: 0xb282724e22d97505,
        source: "ROM/0/81.DAT",
    },
    Landscape {
        area: 242,
        scene: 0x663cdef31c570459,
        source: "ROM/1/38.DAT",
    },
    Landscape {
        area: 145,
        scene: 0x821dac2c5cbe1c49,
        source: "ROM/0/104.DAT",
    },
    Landscape {
        area: 146,
        scene: 0x294e4a17fa8580c9,
        source: "ROM/0/105.DAT",
    },
    Landscape {
        area: 143,
        scene: 0x52b6393be503bd2d,
        source: "ROM/0/88.DAT",
    },
    Landscape {
        area: 144,
        scene: 0x03e8c227488672ed,
        source: "ROM/0/89.DAT",
    },
    Landscape {
        area: 193,
        scene: 0xf8952d4519207742,
        source: "ROM/0/92.DAT",
    },
    Landscape {
        area: 149,
        scene: 0x5b81d2fa1503f56c,
        source: "ROM/0/99.DAT",
    },
    Landscape {
        area: 104,
        scene: 0xe6fb37a00ae36096,
        source: "ROM/0/114.DAT",
    },
    Landscape {
        area: 100,
        scene: 0xcf4bef0af0fb23d6,
        source: "ROM/0/120.DAT",
    },
    Landscape {
        area: 101,
        scene: 0x08ec3df35480439d,
        source: "ROM/0/121.DAT",
    },
    Landscape {
        area: 102,
        scene: 0x0665d6aeb5ff364f,
        source: "ROM/0/115.DAT",
    },
    Landscape {
        area: 103,
        scene: 0x687abf25c0e09539,
        source: "ROM/0/102.DAT",
    },
    Landscape {
        area: 140,
        scene: 0xd72976f6a6d43419,
        source: "ROM/0/95.DAT",
    },
    Landscape {
        area: 190,
        scene: 0xa2b942d067711050,
        source: "ROM/1/14.DAT",
    },
    Landscape {
        area: 230,
        scene: 0x6ed946f79fedf682,
        source: "ROM/1/31.DAT",
    },
    Landscape {
        area: 231,
        scene: 0x572c254b7c1962fe,
        source: "ROM/1/32.DAT",
    },
    Landscape {
        area: 248,
        scene: 0x553c9e55254afb90,
        source: "ROM/1/43.DAT",
    },
    // Norg: logical slot 352 (100 + ordinal 252), owned DAT sha256
    // 363299c8526bc9046ffd4f5ac33a9a3c6979159d699ca01001dc1bd5d721102e.
    // Confirmed visually by the user on 2026-11-01 (norg-candidate-r1).
    Landscape {
        area: NORG,
        scene: NORG_SCENE,
        source: "ROM2/0/27.DAT",
    },
    // Den of Rancor: logical slot 260 (100 + ordinal 160), owned DAT sha256
    // 69c2e9104d3afe5dc2197d4fd560e7f06270f79d5983d80ee491bdc3d58289ab.
    // Verified visually on 2026-11-01 (rancor-candidate-r1, delegated by the user).
    Landscape {
        area: DEN_OF_RANCOR,
        scene: DEN_OF_RANCOR_SCENE,
        source: "ROM2/12/110.DAT",
    },
    // Chamber of Oracles: logical slot 268 (100 + ordinal 168), owned DAT sha256
    // 559c0fad678dd9b2696932572c28eb89c38057c9463e5edc9260c16c4a51666a.
    // Verified visually on 2026-11-01 (oracles-candidate-r1, delegated by the user).
    Landscape {
        area: CHAMBER_OF_ORACLES,
        scene: CHAMBER_OF_ORACLES_SCENE,
        source: "ROM2/0/11.DAT",
    },
    // Ro'Maeve: logical slot 222 (100 + ordinal 122), owned DAT sha256
    // eda96237fdeacc31839af183c50f2f2f20897d824541d3901b4aa27d39f56da5.
    // Verified visually on 2026-11-01 (romaeve-candidate-r1, delegated by the user).
    Landscape {
        area: RO_MAEVE,
        scene: RO_MAEVE_SCENE,
        source: "ROM2/0/3.DAT",
    },
    // Hall of the Gods: logical slot 351 (100 + ordinal 251), owned DAT sha256
    // 5971224edf4a2acd9d5150e6a6a06c0df02c5324d4226bc42e72c9d2b1f2da03.
    // Verified visually on 2026-11-01 (hallgods-candidate-r1, delegated by the user).
    Landscape {
        area: HALL_OF_THE_GODS,
        scene: HALL_OF_THE_GODS_SCENE,
        source: "ROM2/21/114.DAT",
    },
    // Ru'Aun Gardens: logical slot 230 (100 + ordinal 130), owned DAT sha256
    // d9a18b3fa7e7d2596084ad8c74bcb15c1e4946beff90872f39e390e195b941eb.
    // Verified visually on 2026-11-01 (ruaun-candidate-r1, delegated by the user).
    Landscape {
        area: RU_AUN_GARDENS,
        scene: RU_AUN_GARDENS_SCENE,
        source: "ROM2/12/107.DAT",
    },
    // The Celestial Nexus: logical slot 281 (100 + ordinal 181), owned DAT sha256
    // 908f563ff46762d5cb383ad98ac2a7a2b871ba1c99494497de7e4aa0e4d6cd7d.
    // Verified visually on 2026-11-01 (nexus-candidate-r1, delegated by the user).
    Landscape {
        area: CELESTIAL_NEXUS,
        scene: CELESTIAL_NEXUS_SCENE,
        source: "ROM2/12/115.DAT",
    },
    // The Sanctuary of Zi'Tah: logical slot 221 (100 + ordinal 121), owned DAT
    // sha256 c6a692baf254bc78181c2b6bf582e760d57e5fd3f9cb8a7c3b4ec6894186dd6f.
    // Verified visually on 2026-11-02 (zitah-candidate-r1, delegated by the user).
    Landscape {
        area: SANCTUARY_OF_ZITAH,
        scene: SANCTUARY_OF_ZITAH_SCENE,
        source: "ROM2/0/2.DAT",
    },
    // Promyvion - Holla: logical slot 116 (100 + ordinal 16), owned DAT sha256
    // 51189598ecf3855fdc801afa0e8a2b05700fcc73e2c1b836fa97e68f31f21663.
    // Verified visually on 2026-11-02 (holla-candidate-r1, delegated by the user).
    Landscape {
        area: PROMYVION_HOLLA,
        scene: PROMYVION_HOLLA_SCENE,
        source: "ROM3/0/15.DAT",
    },
    // Promyvion - Dem: logical slot 118 (100 + ordinal 18), owned DAT sha256
    // 63c68b1ab656a6e7dcf86446b61b97fa13ddd36546973077c39ef794059825d5.
    // Verified visually on 2026-11-02 (dem-candidate-r1, delegated by the user).
    Landscape {
        area: PROMYVION_DEM,
        scene: PROMYVION_DEM_SCENE,
        source: "ROM3/0/17.DAT",
    },
    // Promyvion - Mea: logical slot 120 (100 + ordinal 20), owned DAT sha256
    // 3813960f3c8f4644b0aef51d5ad9aad3e3983f8d1b34cd504c7ca4e443d62343.
    // Verified visually on 2026-11-02 (mea-candidate-r1, delegated by the user).
    Landscape {
        area: PROMYVION_MEA,
        scene: PROMYVION_MEA_SCENE,
        source: "ROM3/0/19.DAT",
    },
    // Behemoth's Dominion: logical slot 227 (100 + ordinal 127), owned DAT
    // sha256 4d93c8579685f4c16d7b89828273aaae57e4b5397ac5fb6b1f42934219e9f205
    // (header tag `f_qu`, shared with Qufim's tileset; a different layout).
    // Verified visually on 2026-11-02 (behemoth-candidate-r2, delegated by the
    // user). The scene is the owned DAT's identity; the staged r2 bundle only
    // rebuilds its visual mesh (a documented local cutout override).
    Landscape {
        area: BEHEMOTHS_DOMINION,
        scene: BEHEMOTHS_DOMINION_SCENE,
        source: "ROM/1/3.DAT",
    },
    // The Stellar Fulcrum: logical slot 279 (100 + ordinal 179), owned DAT
    // sha256 10e91675dc07fbfc0ee0a3e259d63d6268ab22eb210adff25a352680571dea2f
    // (header tag `d_de`, shared with the Delkfutt family). Verified visually
    // on 2026-11-02 (fulcrum-candidate-r1, delegated by the user).
    Landscape {
        area: STELLAR_FULCRUM,
        scene: STELLAR_FULCRUM_SCENE,
        source: "ROM2/0/16.DAT",
    },
    // La'Loff Amphitheater: logical slot 280 (100 + ordinal 180), owned DAT
    // sha256 b8b63bc1ec45d73dd1a211e9356bb25cfec8ba9009e11cb3d481a4288564e1f9.
    // Verified visually on 2026-11-02 (laloff-candidate-r1, delegated by the
    // user).
    Landscape {
        area: LALOFF_AMPHITHEATER,
        scene: LALOFF_AMPHITHEATER_SCENE,
        source: "ROM2/12/114.DAT",
    },
    // Riverne - Site #B01: logical slot 129 (100 + ordinal 29), owned DAT
    // sha256 eeb4be9d00a59e051b4c036854ea4acb4390680ab2474564fa6eae7381137d00.
    // Verified visually on 2026-11-02 (riverneb01-candidate-r1, delegated by
    // the user).
    Landscape {
        area: RIVERNE_B01,
        scene: RIVERNE_B01_SCENE,
        source: "ROM3/0/28.DAT",
    },
    // Tavnazian Safehold: logical slot 126 (100 + ordinal 26), owned DAT
    // sha256 5de78e3bf711f5ddd49631b221406c358cb073a4c3863d5d8dcde542f9370d94
    // (header tag `t_ta`). Identified by the area-name row and its own name
    // table (Despachiaire, Prishe, Justinius); see safehold-candidate-r1.
    Landscape {
        area: TAVNAZIAN_SAFEHOLD,
        scene: TAVNAZIAN_SAFEHOLD_SCENE,
        source: "ROM3/0/25.DAT",
    },
    // Lufaise Meadows: logical slot 124 (100 + ordinal 24), owned DAT
    // sha256 23caa71a478fa48fc7d6474c2ec7acd69d8cbee2a06e58fd4649d13c5c3de7e3
    // (header tag `f_ta`, shared with Misareaux Coast `ROM3/0/24.DAT`, a
    // different file). See lufaise-candidate-r1; the staged bundle rebuilds
    // only its visual mesh (a documented local cutout override).
    Landscape {
        area: LUFAISE_MEADOWS,
        scene: LUFAISE_MEADOWS_SCENE,
        source: "ROM3/0/23.DAT",
    },
    // The Spires of Holla, Dem and Mea (`cop-working-r3`): logical slots
    // 117/119/121 (100 + ordinals 17/19/21), the ~4.8 MB sibling of each
    // Promyvion's `d_ho`/`d_de`/`d_me` tag. Owned DAT sha256 6c8e7836…,
    // 3a71c462… and 6e5722e1…; identified by the area-name rows and each
    // zone's own name table (Wreaker, Progenerator, Delver); see
    // spires-candidate-r1. Arena floors are static geometry (not effects).
    Landscape {
        area: SPIRE_OF_HOLLA,
        scene: SPIRE_OF_HOLLA_SCENE,
        source: "ROM3/0/16.DAT",
    },
    Landscape {
        area: SPIRE_OF_DEM,
        scene: SPIRE_OF_DEM_SCENE,
        source: "ROM3/0/18.DAT",
    },
    Landscape {
        area: SPIRE_OF_MEA,
        scene: SPIRE_OF_MEA_SCENE,
        source: "ROM3/0/20.DAT",
    },
    // Chains of Promathia chapter 2 (`cop-working-r4`, checkpoint 27D):
    // Misareaux Coast (slot 125, `ROM3/0/24.DAT` [f_ta], sha256 62095ea3…,
    // Lufaise's tag sibling), Phomiuna Aqueducts (slot 127, `ROM3/0/26.DAT`
    // [d_re], 5f787eff…), Riverne - Site #A01 (slot 130, `ROM3/0/29.DAT`
    // [d_ba], 26498b9e…, Riverne B01's tag sibling) and Monarch Linn (slot
    // 131, `ROM3/0/30.DAT` [d_ba], 3e247b7b…). Identified by the area-name
    // rows and each zone's own name table; see cop-ch2-candidate-r1.
    Landscape {
        area: MISAREAUX_COAST,
        scene: MISAREAUX_COAST_SCENE,
        source: "ROM3/0/24.DAT",
    },
    Landscape {
        area: PHOMIUNA_AQUEDUCTS,
        scene: PHOMIUNA_AQUEDUCTS_SCENE,
        source: "ROM3/0/26.DAT",
    },
    Landscape {
        area: RIVERNE_A01,
        scene: RIVERNE_A01_SCENE,
        source: "ROM3/0/29.DAT",
    },
    Landscape {
        area: MONARCH_LINN,
        scene: MONARCH_LINN_SCENE,
        source: "ROM3/0/30.DAT",
    },
    // Chains of Promathia chapter 3 (`cop-working-r5`, checkpoint 27E):
    // Carpenters' Landing (slot 102, `ROM3/0/1.DAT` [f_ju], sha256
    // 34b230ba…), Attohwa Chasm (slot 107, `ROM3/0/6.DAT` [f_el], 7afb74c2…,
    // Boneyard Gully's tag sibling), Pso'Xja (slot 109, `ROM3/0/8.DAT`
    // [d_ga], f41858be…) and The Shrouded Maw (slot 110, `ROM3/0/9.DAT`
    // [d_ga], 8cbd6a31…, Pso'Xja's tag sibling). Identified by the area-name
    // rows and each zone's own name table; see cop-ch3-candidate-r1.
    Landscape {
        area: CARPENTERS_LANDING,
        scene: CARPENTERS_LANDING_SCENE,
        source: "ROM3/0/1.DAT",
    },
    Landscape {
        area: ATTOHWA_CHASM,
        scene: ATTOHWA_CHASM_SCENE,
        source: "ROM3/0/6.DAT",
    },
    Landscape {
        area: PSOXJA,
        scene: PSOXJA_SCENE,
        source: "ROM3/0/8.DAT",
    },
    Landscape {
        area: SHROUDED_MAW,
        scene: SHROUDED_MAW_SCENE,
        source: "ROM3/0/9.DAT",
    },
    // Chains of Promathia chapter 4 (`cop-working-r6`, checkpoint 27F):
    // Sacrarium (slot 128, `ROM3/0/27.DAT` [d_re], sha256 a4bc2712…,
    // Phomiuna Aqueducts' tag sibling) and Sealion's Den (slot 132,
    // `ROM3/0/31.DAT` [d_sk], 57317f64…). Identified by the area-name rows and
    // each zone's own name table; see cop-ch4-candidate-r1.
    Landscape {
        area: SACRARIUM,
        scene: SACRARIUM_SCENE,
        source: "ROM3/0/27.DAT",
    },
    Landscape {
        area: SEALIONS_DEN,
        scene: SEALIONS_DEN_SCENE,
        source: "ROM3/0/31.DAT",
    },
    // Chains of Promathia chapter 5 (`cop-working-r7`, checkpoint 27G):
    // Promyvion - Vahzl (slot 122, `ROM3/0/21.DAT` [d_va], sha256
    // e2ffd305…) and the Spire of Vahzl (slot 123, `ROM3/0/22.DAT` [d_va],
    // be2a787d…), tag siblings told apart by hash, size, scene and name
    // table. The Spire's arena floor is drawn static geometry (not effect
    // programs); see cop-ch5-candidate-r1.
    Landscape {
        area: PROMYVION_VAHZL,
        scene: PROMYVION_VAHZL_SCENE,
        source: "ROM3/0/21.DAT",
    },
    Landscape {
        area: SPIRE_OF_VAHZL,
        scene: SPIRE_OF_VAHZL_SCENE,
        source: "ROM3/0/22.DAT",
    },
    // Chains of Promathia 5-3, Louverance's path (`cop-working-r8`,
    // checkpoint 27H): Oldton Movalpolos (slot 111, `ROM3/0/10.DAT` [d_go],
    // sha256 79054557…), Newton Movalpolos (slot 112, `ROM3/0/11.DAT`,
    // 98156c3f…) and Mine Shaft #2716 (slot 113, `ROM3/0/12.DAT`, b6e2e553…),
    // tag siblings told apart by hash, size, scene and name table; plain
    // bakes, see cop-ch5b-candidate-r1.
    Landscape {
        area: OLDTON_MOVALPOLOS,
        scene: OLDTON_MOVALPOLOS_SCENE,
        source: "ROM3/0/10.DAT",
    },
    Landscape {
        area: NEWTON_MOVALPOLOS,
        scene: NEWTON_MOVALPOLOS_SCENE,
        source: "ROM3/0/11.DAT",
    },
    Landscape {
        area: MINE_SHAFT,
        scene: MINE_SHAFT_SCENE,
        source: "ROM3/0/12.DAT",
    },
    // Chains of Promathia 5-3, Ulmia's path (`cop-working-r9`, checkpoint
    // 27H2): Uleguerand Range (slot 105, `ROM3/0/4.DAT` [f_xa], sha256
    // 064767f3…), Bearclaw Pinnacle (slot 106, `ROM3/0/5.DAT` [f_xa],
    // 8969a72b…) and Boneyard Gully (slot 108, `ROM3/0/7.DAT` [f_el],
    // ea9877dd…), told apart from their tag siblings by hash, size, scene and
    // name table; see cop-ch5c-candidate-r1.
    Landscape {
        area: ULEGUERAND_RANGE,
        scene: ULEGUERAND_RANGE_SCENE,
        source: "ROM3/0/4.DAT",
    },
    Landscape {
        area: BEARCLAW_PINNACLE,
        scene: BEARCLAW_PINNACLE_SCENE,
        source: "ROM3/0/5.DAT",
    },
    Landscape {
        area: BONEYARD_GULLY,
        scene: BONEYARD_GULLY_SCENE,
        source: "ROM3/0/7.DAT",
    },
    // Chains of Promathia chapter 8 (`cop-working-r12`, checkpoint 27J):
    // Al'Taieu (slot 133, `ROM3/0/32.DAT` [f_si], sha256 21981405…), the
    // Grand Palace of Hu'Xzoi (slot 134, `ROM3/0/33.DAT` [d_si], ec377a94…)
    // and The Garden of Ru'Hmet (slot 135, `ROM3/0/34.DAT` [d_si],
    // 32c172cd…), the two palaces told apart from each other and from
    // Empyreal Paradox (`d_si`, unregistered) by hash, size, scene and name
    // table; see cop-ch8-candidate-r1. Ru'Hmet's bundle merges its
    // bit-identical visual vertices (a lossless local re-index).
    Landscape {
        area: AL_TAIEU,
        scene: AL_TAIEU_SCENE,
        source: "ROM3/0/32.DAT",
    },
    Landscape {
        area: GRAND_PALACE_OF_HU_XZOI,
        scene: GRAND_PALACE_OF_HU_XZOI_SCENE,
        source: "ROM3/0/33.DAT",
    },
    Landscape {
        area: GARDEN_OF_RU_HMET,
        scene: GARDEN_OF_RU_HMET_SCENE,
        source: "ROM3/0/34.DAT",
    },
    // Bibiki Bay (`cop-working-r14`, checkpoint 27L): slot 103,
    // `ROM3/0/3.DAT` [f_pa], sha256 f375aef0…, the 7-4 Dalham zone; a plain
    // bake (cop-bibiki-candidate-r1). Its sea and the Manaclipper ship
    // (`ROM3/0/2.DAT`, which does not parse) are not staged.
    Landscape {
        area: BIBIKI_BAY,
        scene: BIBIKI_BAY_SCENE,
        source: "ROM3/0/3.DAT",
    },
    // Empyreal Paradox (`cop-working-r19`, checkpoint 27Q): slot 136,
    // `ROM3/0/35.DAT` [d_si], sha256 06b3ab82…, the 8-4 Dawn arena. Its arena
    // floors are type-5 effect programs, drawn by the 27Q opt-in bake
    // (paradox-candidate-r4); see paradox-candidate-r1 for the identification.
    Landscape {
        area: EMPYREAL_PARADOX,
        scene: EMPYREAL_PARADOX_SCENE,
        source: "ROM3/0/35.DAT",
    },
    // Aht Urhgan Whitegate (`toau-working-r1`, checkpoint 28A): logical slot
    // 150 (100 + ordinal 50), `ROM4/0/3.DAT` [t_gu], sha256 c8edabd9…44d4,
    // 9,087,552 bytes. Identified by area-name row 50 and its own name table
    // (Naja Salaheem, Aphmau, Nashmeira, Raubahn, the Runic Portal); not its
    // `t_gu` sibling Nashmau (`ROM4/0/6.DAT`). See whitegate-candidate-r1.
    Landscape {
        area: AHT_URHGAN_WHITEGATE,
        scene: AHT_URHGAN_WHITEGATE_SCENE,
        source: "ROM4/0/3.DAT",
    },
    // Al Zahbi (checkpoint 28A): logical slot 148, `ROM4/0/2.DAT` [d_gu],
    // sha256 ceeec74b…2b6d, 10,603,376 bytes; area-name row 48, name table
    // with General Najelith and the Besieged forces. See alzahbi-candidate-r1.
    Landscape {
        area: AL_ZAHBI,
        scene: AL_ZAHBI_SCENE,
        source: "ROM4/0/2.DAT",
    },
    // Wajaom Woodlands (checkpoint 28C): logical slot 151, `ROM4/1/99.DAT`
    // [wf_g], sha256 4d9547fa…e7a7, 13,158,704 bytes, a later patch file (the
    // original `ROM4/0/4.DAT` is absent, so this is today's client geometry).
    // Area-name row 51; its name table holds the Leypoint and Kubool Ja. See
    // toau-ch1-candidate-r1.
    Landscape {
        area: WAJAOM_WOODLANDS,
        scene: WAJAOM_WOODLANDS_SCENE,
        source: "ROM4/1/99.DAT",
    },
    // Bhaflau Thickets (checkpoint 28C): logical slot 152, `ROM4/7/55.DAT`
    // [wf_g], sha256 6a092535…fb652, 11,123,536 bytes, a later patch file
    // (the original `ROM4/0/5.DAT` is absent). Area-name row 52; its name
    // table holds the Runic Portal and Daswil of the Mamool Ja Staging Point.
    // See toau-ch1-candidate-r1.
    Landscape {
        area: BHAFLAU_THICKETS,
        scene: BHAFLAU_THICKETS_SCENE,
        source: "ROM4/7/55.DAT",
    },
    // Checkpoint 28D (see toau-ch2-candidate-r1): Nashmau, logical slot 153,
    // `ROM4/0/6.DAT` [t_gu], Whitegate's tag sibling, told apart by size,
    // hash and its own name table (Pyopyoroon).
    Landscape {
        area: NASHMAU,
        scene: NASHMAU_SCENE,
        source: "ROM4/0/6.DAT",
    },
    // Caedarva Mire, logical slot 179, `ROM4/0/32.DAT` [f_go]; its name
    // table holds Jazaraat and his Headstone.
    Landscape {
        area: CAEDARVA_MIRE,
        scene: CAEDARVA_MIRE_SCENE,
        source: "ROM4/0/32.DAT",
    },
    // Aydeewa Subterrane, logical slot 168, `ROM4/0/21.DAT` [d_ri].
    Landscape {
        area: AYDEEWA_SUBTERRANE,
        scene: AYDEEWA_SUBTERRANE_SCENE,
        source: "ROM4/0/21.DAT",
    },
    // Alzadaal Undersea Ruins, logical slot 172, `ROM4/0/25.DAT` [d_at].
    Landscape {
        area: ALZADAAL_UNDERSEA_RUINS,
        scene: ALZADAAL_UNDERSEA_RUINS_SCENE,
        source: "ROM4/0/25.DAT",
    },
    // Checkpoint 28E (see toau-ch3-candidate-r1): Arrapago Reef, logical
    // slot 154, `ROM4/0/7.DAT` [d_pa]; its name table holds the Cutter.
    Landscape {
        area: ARRAPAGO_REEF,
        scene: ARRAPAGO_REEF_SCENE,
        source: "ROM4/0/7.DAT",
    },
    // Checkpoint 28F (see toau-ch4-candidate-r1): Mount Zhayolm, logical
    // slot 161, `ROM4/0/14.DAT` [f_ma], and the Navukgo Execution Chamber,
    // slot 164, `ROM4/0/17.DAT` [d_ma]; their name tables hold the field
    // rows and the Decorative Bronze Gate with Khimaira 13.
    Landscape {
        area: MOUNT_ZHAYOLM,
        scene: MOUNT_ZHAYOLM_SCENE,
        source: "ROM4/0/14.DAT",
    },
    Landscape {
        area: NAVUKGO_EXECUTION_CHAMBER,
        scene: NAVUKGO_EXECUTION_CHAMBER_SCENE,
        source: "ROM4/0/17.DAT",
    },
    // Checkpoint 28G (see toau-ch5-candidate-r1): the Jade Sepulcher, logical
    // slot 167, `ROM4/0/20.DAT` [d_ri]; Periqia, slot 156, `ROM4/0/9.DAT`
    // [d_pa]; Talacca Cove, slot 157, `ROM4/0/10.DAT` [d_pa]. Their name
    // tables hold Lancelord Gaheel Ja, K23H1-LAMIA and Gessho.
    Landscape {
        area: JADE_SEPULCHER,
        scene: JADE_SEPULCHER_SCENE,
        source: "ROM4/0/20.DAT",
    },
    Landscape {
        area: PERIQIA,
        scene: PERIQIA_SCENE,
        source: "ROM4/0/9.DAT",
    },
    Landscape {
        area: TALACCA_COVE,
        scene: TALACCA_COVE_SCENE,
        source: "ROM4/0/10.DAT",
    },
    // Checkpoint 28H (see toau-ch6-candidate-r1): Nyzul Isle, logical slot
    // 177, `ROM4/0/30.DAT` [d_at], the largest Aht Urhgan bake (3.07M
    // vertices, under the bundle bound: a plain bake, reproducible byte for
    // byte). Its name table holds Amnaf, the Imperial Gears, Raubahn,
    // Razfahd and Alexander.
    Landscape {
        area: NYZUL_ISLE,
        scene: NYZUL_ISLE_SCENE,
        source: "ROM4/0/30.DAT",
    },
    // Gate N5 (see the private N5 gate notes): Full Moon Fountain, logical slot
    // 270, `ROM2/0/12.DAT` [d_wi], and Toraimarai Canal, slot 269,
    // `ROM/0/65.DAT` [d_wi]; their name tables (slots 6890 and 6889) hold the
    // Moon Spirals, Ajido-Marujido and the Cardian aces, and the Animastery's
    // Tome of Magic and Marble Doors. Plain bakes (106,474 and 504,484
    // collision triangles).
    Landscape {
        area: FULL_MOON_FOUNTAIN,
        scene: FULL_MOON_FOUNTAIN_SCENE,
        source: "ROM2/0/12.DAT",
    },
    Landscape {
        area: TORAIMARAI_CANAL,
        scene: TORAIMARAI_CANAL_SCENE,
        source: "ROM/0/65.DAT",
    },
    // Gate N6 (see the private N6 gate notes): Rabao (slot 347, `ROM2/12/123.DAT`
    // [t_ri]) and the Gustav Tunnel (312, `ROM2/12/121.DAT` [d_ki]) for
    // Bastok 9-1; the Inner and Outer Horutoto Ruins (292 `ROM/0/112.DAT`,
    // 294 `ROM/1/15.DAT` [h_sa]) and the Boyahda Tree (253, `ROM2/0/8.DAT`
    // [d_bo]) for Windurst 8-2 and 9-1. Plain bakes (99,711 / 173,459 /
    // 279,450 / 297,469 / 335,309 collision triangles).
    Landscape {
        area: RABAO,
        scene: RABAO_SCENE,
        source: "ROM2/12/123.DAT",
    },
    Landscape {
        area: GUSTAV_TUNNEL,
        scene: GUSTAV_TUNNEL_SCENE,
        source: "ROM2/12/121.DAT",
    },
    Landscape {
        area: INNER_HORUTOTO_RUINS,
        scene: INNER_HORUTOTO_RUINS_SCENE,
        source: "ROM/0/112.DAT",
    },
    Landscape {
        area: OUTER_HORUTOTO_RUINS,
        scene: OUTER_HORUTOTO_RUINS_SCENE,
        source: "ROM/1/15.DAT",
    },
    Landscape {
        area: BOYAHDA_TREE,
        scene: BOYAHDA_TREE_SCENE,
        source: "ROM2/0/8.DAT",
    },
    // re797: the three [S] areas the Batallia, Rolanberry and Sauromugue
    // maws lead to (WotG mission 1): logical slots 184, 191 and 198 (100 +
    // ordinal), `ROM5/0/4.DAT`, `ROM5/0/11.DAT` and `ROM5/0/18.DAT` (14.6,
    // 15.5 and 14.6 MB), beside their verified [S] siblings (80 `ROM5/0/0`,
    // 82 `/2`, 90 `/10`, 97 `/17`). Each name table (slot 6720 + ordinal)
    // holds the zone's own Cavernous Maw and Cait Sith; each event bank's
    // maw block holds the maw's add and warp events. Plain bakes (527,910 /
    // 479,503 / 544,624 collision triangles), the near level of detail
    // spliced (`bake_zone_water --near-detail`).
    Landscape {
        area: BATALLIA_DOWNS_S,
        scene: BATALLIA_DOWNS_S_SCENE,
        source: "ROM5/0/4.DAT",
    },
    Landscape {
        area: ROLANBERRY_FIELDS_S,
        scene: ROLANBERRY_FIELDS_S_SCENE,
        source: "ROM5/0/11.DAT",
    },
    Landscape {
        area: SAUROMUGUE_CHAMPAIGN_S,
        scene: SAUROMUGUE_CHAMPAIGN_S_SCENE,
        source: "ROM5/0/18.DAT",
    },
    // re800: the [S] twins of the East Ronfaure, North Gustaberg and West
    // Sarutabaruta maws and the Bastok and Windurst [S] cities (WotG's
    // second slice): logical slots 181, 187, 188, 194 and 195 (100 +
    // ordinal), `ROM5/0/1.DAT`, `/7`, `/8`, `/14` and `/15`. Each name table
    // (slot 6720 + ordinal) is the zone's own. Plain bakes (489,281 /
    // 113,345 / 583,566 / 123,878 / 355,242 collision triangles), the near
    // level of detail spliced (`bake_zone_water --near-detail`).
    Landscape {
        area: EAST_RONFAURE_S,
        scene: EAST_RONFAURE_S_SCENE,
        source: "ROM5/0/1.DAT",
    },
    Landscape {
        area: BASTOK_MARKETS_S,
        scene: BASTOK_MARKETS_S_SCENE,
        source: "ROM5/0/7.DAT",
    },
    Landscape {
        area: NORTH_GUSTABERG_S,
        scene: NORTH_GUSTABERG_S_SCENE,
        source: "ROM5/0/8.DAT",
    },
    Landscape {
        area: WINDURST_WATERS_S,
        scene: WINDURST_WATERS_S_SCENE,
        source: "ROM5/0/14.DAT",
    },
    Landscape {
        area: WEST_SARUTABARUTA_S,
        scene: WEST_SARUTABARUTA_S_SCENE,
        source: "ROM5/0/15.DAT",
    },
    // re802: the areas of the Windurst Crystal War quests: Fort
    // Karugo-Narugo [S] (logical slot 196, `ROM5/0/16.DAT`) and Crawlers'
    // Nest [S] (slot 271, `ROM5/0/27.DAT`). Each name table (slot 6720 +
    // ordinal) is the zone's own. Plain bakes (488,932 / 466,597 collision
    // triangles), the near level of detail spliced (`bake_zone_water
    // --near-detail`).
    Landscape {
        area: FORT_KARUGO_NARUGO_S,
        scene: FORT_KARUGO_NARUGO_S_SCENE,
        source: "ROM5/0/16.DAT",
    },
    Landscape {
        area: CRAWLERS_NEST_S,
        scene: CRAWLERS_NEST_S_SCENE,
        source: "ROM5/0/27.DAT",
    },
    // re803: Abyssea's first three areas, entered through the Cavernous
    // Maws of La Theine Plateau, Konschtat Highlands and Tahrongi Canyon
    // (`abyssea`): logical slots 232, 115 and 145 (100 + ordinal),
    // `ROM/240/108.DAT`, `/106` and `/107`. Each name table (slot 6720 +
    // ordinal) is the zone's own. Plain bakes (483,870 / 399,860 / 365,862
    // collision triangles), the near level of detail spliced
    // (`bake_zone_water --near-detail`).
    Landscape {
        area: ABYSSEA_LA_THEINE,
        scene: ABYSSEA_LA_THEINE_SCENE,
        source: "ROM/240/108.DAT",
    },
    Landscape {
        area: ABYSSEA_KONSCHTAT,
        scene: ABYSSEA_KONSCHTAT_SCENE,
        source: "ROM/240/106.DAT",
    },
    Landscape {
        area: ABYSSEA_TAHRONGI,
        scene: ABYSSEA_TAHRONGI_SCENE,
        source: "ROM/240/107.DAT",
    },
    // re806: the areas of the San d'Oria and Bastok Crystal War quests:
    // Vunkerl Inlet [S] (logical slot 183, `ROM5/0/3.DAT`), Grauberg [S]
    // (189, `/9`), Garlaige Citadel [S] (264, `/26`; LandSandBoat's zone
    // lines lead to it from Sauromugue Champaign [S], so Beaucedine Glacier
    // [S] is not needed) and The Eldieme Necropolis [S] (275, `/28`). Each
    // name table (slot 6720 + ordinal) is the zone's own. Plain bakes
    // (453,288 / 505,006 / 390,537 / 476,418 collision triangles), the near
    // level of detail spliced where the zone has one (`bake_zone_water
    // --near-detail`).
    Landscape {
        area: VUNKERL_INLET_S,
        scene: VUNKERL_INLET_S_SCENE,
        source: "ROM5/0/3.DAT",
    },
    Landscape {
        area: GRAUBERG_S,
        scene: GRAUBERG_S_SCENE,
        source: "ROM5/0/9.DAT",
    },
    Landscape {
        area: GARLAIGE_CITADEL_S,
        scene: GARLAIGE_CITADEL_S_SCENE,
        source: "ROM5/0/26.DAT",
    },
    Landscape {
        area: ELDIEME_NECROPOLIS_S,
        scene: ELDIEME_NECROPOLIS_S_SCENE,
        source: "ROM5/0/28.DAT",
    },
    // re810: Abyssea's next six areas, entered through the Cavernous Maws
    // of Buburimu Peninsula, Valkurm Dunes, Jugner Forest, South
    // Gustaberg, Xarcabard and North Gustaberg (`abyssea`): logical slots
    // 315-318, 353 and 354 (100 + ordinal) through the owned FTABLE,
    // `ROM/254/7.DAT`, `/8`, `/9`, `ROM/258/110.DAT`, `/111` and `/112`.
    // Each name table (slot 6720 + ordinal) is the zone's own. Plain bakes
    // (548,100 / 221,753 / 389,396 / 650,233 / 436,126 / 416,205 collision
    // triangles), the near level of detail spliced where the zone has one
    // (`bake_zone_water --near-detail`).
    Landscape {
        area: ABYSSEA_ATTOHWA,
        scene: ABYSSEA_ATTOHWA_SCENE,
        source: "ROM/254/7.DAT",
    },
    Landscape {
        area: ABYSSEA_MISAREAUX,
        scene: ABYSSEA_MISAREAUX_SCENE,
        source: "ROM/254/8.DAT",
    },
    Landscape {
        area: ABYSSEA_VUNKERL,
        scene: ABYSSEA_VUNKERL_SCENE,
        source: "ROM/254/9.DAT",
    },
    Landscape {
        area: ABYSSEA_ALTEPA,
        scene: ABYSSEA_ALTEPA_SCENE,
        source: "ROM/258/110.DAT",
    },
    Landscape {
        area: ABYSSEA_ULEGUERAND,
        scene: ABYSSEA_ULEGUERAND_SCENE,
        source: "ROM/258/111.DAT",
    },
    Landscape {
        area: ABYSSEA_GRAUBERG,
        scene: ABYSSEA_GRAUBERG_SCENE,
        source: "ROM/258/112.DAT",
    },
    // re814: La Vaule [S] (logical slot 185, `ROM5/0/5.DAT`), WotG
    // missions 6 and 7 (the only area behind Jugner Forest [S]'s zone line
    // `z2aa`); its name table is the zone's own (slot 6805). Plain bake
    // (390,448 collision triangles), the near level of detail spliced
    // (`bake_zone_water --near-detail`).
    Landscape {
        area: LA_VAULE_S,
        scene: LA_VAULE_S_SCENE,
        source: "ROM5/0/5.DAT",
    },
    // re816: Seekers of Adoulin's first areas: Western Adoulin, Eastern
    // Adoulin, Yahse Hunting Grounds and Ceizak Battlegrounds (logical slots
    // 83635 + ordinal through the owned FTABLE, `ROM9/0/3.DAT`, `/4`, `/7`
    // and `/8`). Each name table is the zone's own in the Adoulin block
    // (slot 86235 + ordinal, `formats::entity_names::zone_slot`). Plain
    // bakes (236,873 / 124,741 / 355,286 / 380,321 collision triangles), the
    // near level of detail spliced where the zone has one
    // (`bake_zone_water --near-detail`).
    Landscape {
        area: WESTERN_ADOULIN,
        scene: WESTERN_ADOULIN_SCENE,
        source: "ROM9/0/3.DAT",
    },
    Landscape {
        area: EASTERN_ADOULIN,
        scene: EASTERN_ADOULIN_SCENE,
        source: "ROM9/0/4.DAT",
    },
    Landscape {
        area: YAHSE_HUNTING_GROUNDS,
        scene: YAHSE_HUNTING_GROUNDS_SCENE,
        source: "ROM9/0/7.DAT",
    },
    Landscape {
        area: CEIZAK_BATTLEGROUNDS,
        scene: CEIZAK_BATTLEGROUNDS_SCENE,
        source: "ROM9/0/8.DAT",
    },
    // re839: the areas the blocked story gates wait for: the WotG
    // instances Everbloom Hollow (86, logical slot 186, `ROM5/0/6.DAT`),
    // Ruhotz Silvermines (93, 193, `ROM5/0/13.DAT`) and Ghoyu's Reverie
    // (129, 229, `ROM5/0/20.DAT`), and Seekers of Adoulin's Rala Waterways
    // (258, 83635 + 258, `ROM9/0/5.DAT`), Yorcia Weald (263, `ROM9/0/10.DAT`)
    // and Cirdas Caverns (270, `ROM9/0/17.DAT`). Each name table is the
    // zone's own. Plain bakes (547,601 / 1,185,100 / 551,741 / 722,754 /
    // 612,472 / 1,222,509 collision triangles).
    Landscape {
        area: EVERBLOOM_HOLLOW,
        scene: EVERBLOOM_HOLLOW_SCENE,
        source: "ROM5/0/6.DAT",
    },
    Landscape {
        area: RUHOTZ_SILVERMINES,
        scene: RUHOTZ_SILVERMINES_SCENE,
        source: "ROM5/0/13.DAT",
    },
    Landscape {
        area: GHOYUS_REVERIE,
        scene: GHOYUS_REVERIE_SCENE,
        source: "ROM5/0/20.DAT",
    },
    Landscape {
        area: RALA_WATERWAYS,
        scene: RALA_WATERWAYS_SCENE,
        source: "ROM9/0/5.DAT",
    },
    Landscape {
        area: YORCIA_WEALD,
        scene: YORCIA_WEALD_SCENE,
        source: "ROM9/0/10.DAT",
    },
    Landscape {
        area: CIRDAS_CAVERNS,
        scene: CIRDAS_CAVERNS_SCENE,
        source: "ROM9/0/17.DAT",
    },
    // re847: Seekers of Adoulin 2-5-1's The Celennia Memorial Library (284,
    // logical slot 83919, `ROM/303/26.DAT`; the Adoulin block's name table).
    // A plain bake (5,683 collision triangles).
    Landscape {
        area: CELENNIA_MEMORIAL_LIBRARY,
        scene: CELENNIA_MEMORIAL_LIBRARY_SCENE,
        source: "ROM/303/26.DAT",
    },
    // re855: Wings of the Goddess mission 17's Beaucedine Glacier [S] (136,
    // FTABLE slot 236, `ROM5/0/21.DAT`). A plain bake (354,225 collision
    // triangles).
    Landscape {
        area: BEAUCEDINE_GLACIER_S,
        scene: BEAUCEDINE_GLACIER_S_SCENE,
        source: "ROM5/0/21.DAT",
    },
    // re860: Xarcabard [S] (137, FTABLE slot 237, `ROM5/0/22.DAT`), beyond
    // Beaucedine Glacier [S]'s owned line `z3s2`.
    Landscape {
        area: XARCABARD_S,
        scene: XARCABARD_S_SCENE,
        source: "ROM5/0/22.DAT",
    },
    // re871: Seekers of Adoulin 2-7-1's instance Rala Waterways [U] (259,
    // FTABLE slot 83894, `ROM9/0/6.DAT`; 722,754 collision triangles), Sih
    // Gates (268, slot 83903, `ROM9/0/15.DAT`; 501,677) and 3-3-3's Foret
    // de Hennetiel (262, slot 83897, `ROM9/0/9.DAT`; 433,956). Plain bakes.
    Landscape {
        area: RALA_WATERWAYS_U,
        scene: RALA_WATERWAYS_U_SCENE,
        source: "ROM9/0/6.DAT",
    },
    Landscape {
        area: SIH_GATES,
        scene: SIH_GATES_SCENE,
        source: "ROM9/0/15.DAT",
    },
    Landscape {
        area: FORET_DE_HENNETIEL,
        scene: FORET_DE_HENNETIEL_SCENE,
        source: "ROM9/0/9.DAT",
    },
    // re905: Castle Zvahl Baileys [S] (138, FTABLE slot 238,
    // `ROM5/0/23.DAT`; 604,737 collision triangles), beyond Xarcabard [S]'s
    // owned line `z3t2`. Plain bake.
    Landscape {
        area: CASTLE_ZVAHL_BAILEYS_S,
        scene: CASTLE_ZVAHL_BAILEYS_S_SCENE,
        source: "ROM5/0/23.DAT",
    },
    // re911: Seekers of Adoulin 3-6's Kamihr Drifts (267, FTABLE slot 83902,
    // `ROM9/0/14.DAT`; 673,338 collision triangles) and Woh Gates (273,
    // slot 83908, `ROM9/0/20.DAT`; 461,551) between it and Yorcia Weald and
    // Cirdas Caverns; Castle Zvahl Keep [S] (155, slot 255, `ROM5/0/24.DAT`;
    // 483,174) beyond Castle Zvahl Baileys [S]'s owned line `z3u2`. Plain
    // bakes.
    Landscape {
        area: KAMIHR_DRIFTS,
        scene: KAMIHR_DRIFTS_SCENE,
        source: "ROM9/0/14.DAT",
    },
    Landscape {
        area: WOH_GATES,
        scene: WOH_GATES_SCENE,
        source: "ROM9/0/20.DAT",
    },
    Landscape {
        area: CASTLE_ZVAHL_KEEP_S,
        scene: CASTLE_ZVAHL_KEEP_S_SCENE,
        source: "ROM5/0/24.DAT",
    },
    // The story's stalled gates: Throne Room [S] (156, FTABLE slot 256,
    // `ROM5/0/25.DAT`; 68,717 collision triangles) beyond Castle Zvahl
    // Keep [S]'s owned line `z4b2` (Wings of the Goddess mission 37);
    // Beadeaux [S] (92, slot 192, `ROM5/0/12.DAT`; 419,771) beyond
    // Pashhow Marshlands [S] (the Bastok Crystal War quests); Cirdas
    // Caverns [U] (271, slot 83906, `ROM9/0/18.DAT`; 1,225,621), Seekers
    // of Adoulin 3-6-3's instance. Plain bakes.
    Landscape {
        area: THRONE_ROOM_S,
        scene: THRONE_ROOM_S_SCENE,
        source: "ROM5/0/25.DAT",
    },
    Landscape {
        area: BEADEAUX_S,
        scene: BEADEAUX_S_SCENE,
        source: "ROM5/0/12.DAT",
    },
    Landscape {
        area: CIRDAS_CAVERNS_U,
        scene: CIRDAS_CAVERNS_U_SCENE,
        source: "ROM9/0/18.DAT",
    },
    // The original and Zilart dungeons no earlier gate registered (the
    // nation missions' block holds The Boyahda Tree, Toraimarai Canal, the
    // Horutoto Ruins, Gustav Tunnel and Rabao): each its zone's own file
    // (FTABLE slot 100 + zone), a plain bake, linked to its neighbours by
    // its owned zone lines.
    Landscape {
        area: DRAGONS_AERY,
        scene: DRAGONS_AERY_SCENE,
        source: "ROM2/0/9.DAT",
    },
    Landscape {
        area: SEA_SERPENT_GROTTO,
        scene: SEA_SERPENT_GROTTO_SCENE,
        source: "ROM2/0/15.DAT",
    },
    Landscape {
        area: DANGRUF_WADI,
        scene: DANGRUF_WADI_SCENE,
        source: "ROM/0/52.DAT",
    },
    Landscape {
        area: GUSGEN_MINES,
        scene: GUSGEN_MINES_SCENE,
        source: "ROM/1/16.DAT",
    },
    Landscape {
        area: MAZE_OF_SHAKHRAMI,
        scene: MAZE_OF_SHAKHRAMI_SCENE,
        source: "ROM/0/75.DAT",
    },
    Landscape {
        area: IFRITS_CAULDRON,
        scene: IFRITS_CAULDRON_SCENE,
        source: "ROM2/0/20.DAT",
    },
    Landscape {
        area: LABYRINTH_OF_ONZOZO,
        scene: LABYRINTH_OF_ONZOZO_SCENE,
        source: "ROM2/12/122.DAT",
    },
    // The Cloisters of Tremors, Gales, Storms and Frost (Summoner's artifact
    // quests): each its zone's own file (FTABLE slot 100 + zone), a plain
    // bake, linked to its neighbours by its owned zone lines.
    Landscape {
        area: CLOISTER_OF_TREMORS,
        scene: CLOISTER_OF_TREMORS_SCENE,
        source: "ROM2/0/22.DAT",
    },
    Landscape {
        area: CLOISTER_OF_GALES,
        scene: CLOISTER_OF_GALES_SCENE,
        source: "ROM2/0/17.DAT",
    },
    Landscape {
        area: CLOISTER_OF_STORMS,
        scene: CLOISTER_OF_STORMS_SCENE,
        source: "ROM2/0/18.DAT",
    },
    Landscape {
        area: CLOISTER_OF_FROST,
        scene: CLOISTER_OF_FROST_SCENE,
        source: "ROM2/0/19.DAT",
    },
    // The Cloisters of Flames and Tides (the Trial by Fire and Trial by
    // Water quests), as the four above.
    Landscape {
        area: CLOISTER_OF_FLAMES,
        scene: CLOISTER_OF_FLAMES_SCENE,
        source: "ROM2/0/21.DAT",
    },
    Landscape {
        area: CLOISTER_OF_TIDES,
        scene: CLOISTER_OF_TIDES_SCENE,
        source: "ROM2/0/23.DAT",
    },
    // Halvung, Mamook and Castle Oztroja [S]: plain areas with no
    // population, each its zone's own file, linked to its neighbours by its
    // owned zone lines.
    Landscape {
        area: HALVUNG,
        scene: HALVUNG_SCENE,
        source: "ROM4/0/15.DAT",
    },
    Landscape {
        area: MAMOOK,
        scene: MAMOOK_SCENE,
        source: "ROM4/0/18.DAT",
    },
    Landscape {
        area: CASTLE_OZTROJA_S,
        scene: CASTLE_OZTROJA_S_SCENE,
        source: "ROM5/0/19.DAT",
    },
    // Ve'Lugannon Palace and the Shrine of Ru'Avitau, the Sky's inner
    // areas: plain areas as the three above, linked to Ru'Aun Gardens by
    // their owned zone lines.
    Landscape {
        area: VELUGANNON_PALACE,
        scene: VELUGANNON_PALACE_SCENE,
        source: "ROM2/12/112.DAT",
    },
    Landscape {
        area: SHRINE_OF_RUAVITAU,
        scene: SHRINE_OF_RUAVITAU_SCENE,
        source: "ROM2/12/113.DAT",
    }, // The ten original Dynamis areas (`crate::dynamis`): entered only
    // through their entry NPCs and left through the Somnial Threshold or
    // the ejection (warp sites, no walking links).
    Landscape {
        area: DYNAMIS_SAN_DORIA,
        scene: DYNAMIS_SAN_DORIA_SCENE,
        source: "ROM2/12/116.DAT",
    },
    Landscape {
        area: DYNAMIS_BASTOK,
        scene: DYNAMIS_BASTOK_SCENE,
        source: "ROM2/12/117.DAT",
    },
    Landscape {
        area: DYNAMIS_WINDURST,
        scene: DYNAMIS_WINDURST_SCENE,
        source: "ROM2/12/118.DAT",
    },
    Landscape {
        area: DYNAMIS_JEUNO,
        scene: DYNAMIS_JEUNO_SCENE,
        source: "ROM2/12/119.DAT",
    },
    Landscape {
        area: DYNAMIS_BEAUCEDINE,
        scene: DYNAMIS_BEAUCEDINE_SCENE,
        source: "ROM2/12/108.DAT",
    },
    Landscape {
        area: DYNAMIS_XARCABARD,
        scene: DYNAMIS_XARCABARD_SCENE,
        source: "ROM2/12/109.DAT",
    },
    Landscape {
        area: DYNAMIS_VALKURM,
        scene: DYNAMIS_VALKURM_SCENE,
        source: "ROM3/5/2.DAT",
    },
    Landscape {
        area: DYNAMIS_BUBURIMU,
        scene: DYNAMIS_BUBURIMU_SCENE,
        source: "ROM3/5/3.DAT",
    },
    Landscape {
        area: DYNAMIS_QUFIM,
        scene: DYNAMIS_QUFIM_SCENE,
        source: "ROM3/5/4.DAT",
    },
    Landscape {
        area: DYNAMIS_TAVNAZIA,
        scene: DYNAMIS_TAVNAZIA_SCENE,
        source: "ROM3/5/5.DAT",
    },
    // Limbus (`crate::limbus`): Temenos (slot 137, `ROM3/3/82.DAT`, sha256
    // 7b29bd7b…), walked into from Al'Taieu by its owned zone lines, and
    // Apollyon (slot 138, `ROM3/5/1.DAT`, 0caa2696…), entered through
    // Al'Taieu's Swirling Vortexes and left through its Radiant Aureoles
    // (warp sites).
    Landscape {
        area: TEMENOS,
        scene: TEMENOS_SCENE,
        source: "ROM3/3/82.DAT",
    },
    Landscape {
        area: APOLLYON,
        scene: APOLLYON_SCENE,
        source: "ROM3/5/1.DAT",
    },
    // Seekers of Adoulin 4-2's Mount Kamihr (282, FTABLE slot 83917,
    // `ROM/315/102.DAT`; 25,397 collision triangles): the summit the
    // missions' `setPos` carries the character to from Kamihr Drifts'
    // Alpine Trail and back (`gate_passages`); no zone lines. Plain bake.
    Landscape {
        area: MOUNT_KAMIHR,
        scene: MOUNT_KAMIHR_SCENE,
        source: "ROM/315/102.DAT",
    },
    // The level-99 areas (`crate::escha`): Escha - Zi'Tah (288, FTABLE
    // slot 83923, `ROM/332/99.DAT`) and Escha - Ru'Aun (289, `ROM/337/59.DAT`),
    // entered through the Undulating Confluences of Qufim Island and
    // Misareaux Coast; Reisenjima (291, `ROM/342/73.DAT`), entered through
    // the Shattered Telepoints; the Walk of Echoes (182, slot 282,
    // `ROM5/0/29.DAT`), Rhapsodies of Vana'diel 2-17's. No zone lines;
    // plain bakes.
    Landscape {
        area: ESCHA_ZITAH,
        scene: ESCHA_ZITAH_SCENE,
        source: "ROM/332/99.DAT",
    },
    Landscape {
        area: ESCHA_RUAUN,
        scene: ESCHA_RUAUN_SCENE,
        source: "ROM/337/59.DAT",
    },
    Landscape {
        area: REISENJIMA,
        scene: REISENJIMA_SCENE,
        source: "ROM/342/73.DAT",
    },
    Landscape {
        area: WALK_OF_ECHOES,
        scene: WALK_OF_ECHOES_SCENE,
        source: "ROM5/0/29.DAT",
    },
    // Assault (`crate::assault`): Leujaoam Sanctum (69, slot 169,
    // `ROM4/0/22.DAT`), entered through the Azouph Isle Runic Seal in
    // Caedarva Mire and left through its Rune of Release (warp ways only).
    // A plain bake.
    Landscape {
        area: LEUJAOAM_SANCTUM,
        scene: LEUJAOAM_SANCTUM_SCENE,
        source: "ROM4/0/22.DAT",
    },
    // Assault: Lebros Cavern (63, slot 163, `ROM4/0/16.DAT`), entered
    // through the Halvung Staging Point's Runic Seal in Mount Zhayolm and
    // left through its Rune of Release (warp ways only). A plain bake.
    Landscape {
        area: LEBROS_CAVERN,
        scene: LEBROS_CAVERN_SCENE,
        source: "ROM4/0/16.DAT",
    },
    // Assault: the Mamool Ja Training Grounds (66, slot 166,
    // `ROM4/0/19.DAT`), entered through the Mamool Ja Staging Point's Runic
    // Seal in Bhaflau Thickets and left through its Rune of Release (warp
    // ways only). A plain bake.
    Landscape {
        area: MAMOOL_JA_TRAINING_GROUNDS,
        scene: MAMOOL_JA_TRAINING_GROUNDS_SCENE,
        source: "ROM4/0/19.DAT",
    },
    // Assault: Ilrusi Atoll (55, slot 155, `ROM4/0/8.DAT`), entered through
    // the Ilrusi Atoll Staging Point's Runic Seal in Arrapago Reef and left
    // through its Rune of Release (warp ways only). A plain bake.
    Landscape {
        area: ILRUSI_ATOLL,
        scene: ILRUSI_ATOLL_SCENE,
        source: "ROM4/0/8.DAT",
    },
];
/// Landscapes of the packaged 84-area working catalog. Migrations bound to that
/// catalog (for example the Wave C regional upgrade) keep requiring exactly
/// these; later admissions such as Norg are appended after them.
pub const WORKING_CATALOG_AREAS: usize = 84;
pub fn working_catalog() -> &'static [Landscape] {
    &VERIFIED[..WORKING_CATALOG_AREAS]
}
/// Norg (zone 252), the first Zilart area admitted beyond the 84-area catalog.
pub const NORG: u16 = 252;
pub const NORG_SCENE: u64 = 0x44550a41d8bd021a;
/// The six remaining Rise of the Zilart areas, appended after Norg. Like Norg
/// they are outside the 84-area working catalog.
pub const DEN_OF_RANCOR: u16 = 160;
pub const DEN_OF_RANCOR_SCENE: u64 = 0x7faa47c340f30906;
pub const CHAMBER_OF_ORACLES: u16 = 168;
pub const CHAMBER_OF_ORACLES_SCENE: u64 = 0x9abccfa40a5ffba6;
pub const RO_MAEVE: u16 = 122;
pub const RO_MAEVE_SCENE: u64 = 0xa6e6c8687c712ceb;
pub const HALL_OF_THE_GODS: u16 = 251;
pub const HALL_OF_THE_GODS_SCENE: u64 = 0x99b1d2af66a426db;
pub const RU_AUN_GARDENS: u16 = 130;
pub const RU_AUN_GARDENS_SCENE: u64 = 0x9f513acfd6b85ed1;
pub const CELESTIAL_NEXUS: u16 = 181;
pub const CELESTIAL_NEXUS_SCENE: u64 = 0xa2a08957bbdfc4ae;
/// Four later admissions appended after the Zilart areas (26W): The
/// Sanctuary of Zi'Tah and the three Promyvion mazes (Holla, Dem, Mea). Also
/// outside the 84-area working catalog.
pub const SANCTUARY_OF_ZITAH: u16 = 121;
pub const SANCTUARY_OF_ZITAH_SCENE: u64 = 0x14233634f47c6dd8;
pub const PROMYVION_HOLLA: u16 = 16;
pub const PROMYVION_HOLLA_SCENE: u64 = 0xab275439e5a52201;
pub const PROMYVION_DEM: u16 = 18;
pub const PROMYVION_DEM_SCENE: u64 = 0x9c313bebae1070a4;
pub const PROMYVION_MEA: u16 = 20;
pub const PROMYVION_MEA_SCENE: u64 = 0xf750ea3206958f3e;
/// Behemoth's Dominion, appended after the Promyvions (`zilart-working-r7`).
/// Also outside the 84-area working catalog.
pub const BEHEMOTHS_DOMINION: u16 = 127;
pub const BEHEMOTHS_DOMINION_SCENE: u64 = 0x0ee3c4a6239cad0b;
/// The three Zilart battlefield arenas, appended after Behemoth's Dominion
/// (`zilart-working-r8`): The Stellar Fulcrum, La'Loff Amphitheater and
/// Riverne - Site #B01. Also outside the 84-area working catalog.
pub const STELLAR_FULCRUM: u16 = 179;
pub const STELLAR_FULCRUM_SCENE: u64 = 0xd5898ee7f4098e13;
pub const LALOFF_AMPHITHEATER: u16 = 180;
pub const LALOFF_AMPHITHEATER_SCENE: u64 = 0x88eed02c20ee6738;
pub const RIVERNE_B01: u16 = 29;
pub const RIVERNE_B01_SCENE: u64 = 0x1051cae11c7abead;
/// The first Chains of Promathia areas, appended after the Zilart arenas
/// (`cop-working-r1`): Tavnazian Safehold and Lufaise Meadows. Also outside
/// the 84-area working catalog.
pub const TAVNAZIAN_SAFEHOLD: u16 = 26;
pub const TAVNAZIAN_SAFEHOLD_SCENE: u64 = 0x6236b0bf011f284c;
pub const LUFAISE_MEADOWS: u16 = 24;
pub const LUFAISE_MEADOWS_SCENE: u64 = 0x78aa4dec15b1c9c9;
/// The three Spires (checkpoint 27C), the Chains of Promathia 1-3
/// battlefield arenas, appended after Lufaise Meadows.
pub const SPIRE_OF_HOLLA: u16 = 17;
pub const SPIRE_OF_HOLLA_SCENE: u64 = 0xa1a1861c1cdf44f6;
pub const SPIRE_OF_DEM: u16 = 19;
pub const SPIRE_OF_DEM_SCENE: u64 = 0x7903d9cb075e5b24;
pub const SPIRE_OF_MEA: u16 = 21;
pub const SPIRE_OF_MEA_SCENE: u64 = 0x0c586a7470af973d;
/// Chains of Promathia chapter 2 (checkpoint 27D), appended after the Spires.
pub const MISAREAUX_COAST: u16 = 25;
pub const MISAREAUX_COAST_SCENE: u64 = 0x02976801fc1c85b7;
pub const PHOMIUNA_AQUEDUCTS: u16 = 27;
pub const PHOMIUNA_AQUEDUCTS_SCENE: u64 = 0xd9b5f6f8f16e7590;
pub const RIVERNE_A01: u16 = 30;
pub const RIVERNE_A01_SCENE: u64 = 0x2139e5204f696842;
pub const MONARCH_LINN: u16 = 31;
pub const MONARCH_LINN_SCENE: u64 = 0xf010f2d86e866ffa;
/// Chains of Promathia chapter 3 (checkpoint 27E), appended after chapter 2.
pub const CARPENTERS_LANDING: u16 = 2;
pub const CARPENTERS_LANDING_SCENE: u64 = 0x76ae8305bd0b34c9;
pub const ATTOHWA_CHASM: u16 = 7;
pub const ATTOHWA_CHASM_SCENE: u64 = 0x8714130c383ca9b0;
pub const PSOXJA: u16 = 9;
pub const PSOXJA_SCENE: u64 = 0x09be029d6817d999;
pub const SHROUDED_MAW: u16 = 10;
pub const SHROUDED_MAW_SCENE: u64 = 0x63e19327ca94f70e;
/// Chains of Promathia chapter 4 (checkpoint 27F), appended after chapter 3.
pub const SACRARIUM: u16 = 28;
pub const SACRARIUM_SCENE: u64 = 0xd7e2aafefb675c56;
pub const SEALIONS_DEN: u16 = 32;
pub const SEALIONS_DEN_SCENE: u64 = 0x4c1123ade9f84ec1;
/// Chains of Promathia chapter 5 (checkpoint 27G), appended after chapter 4.
pub const PROMYVION_VAHZL: u16 = 22;
pub const PROMYVION_VAHZL_SCENE: u64 = 0xd02244757106050e;
pub const SPIRE_OF_VAHZL: u16 = 23;
pub const SPIRE_OF_VAHZL_SCENE: u64 = 0x725dd3a6d25390d5;
/// Chains of Promathia 5-3, Louverance's path (checkpoint 27H), appended
/// after chapter 5.
pub const OLDTON_MOVALPOLOS: u16 = 11;
pub const OLDTON_MOVALPOLOS_SCENE: u64 = 0xbb69a6ff1b453c64;
pub const NEWTON_MOVALPOLOS: u16 = 12;
pub const NEWTON_MOVALPOLOS_SCENE: u64 = 0x5f280878472a1cf1;
pub const MINE_SHAFT: u16 = 13;
pub const MINE_SHAFT_SCENE: u64 = 0x25d352997a6bb8de;
/// Chains of Promathia 5-3, Ulmia's path (checkpoint 27H2), appended after
/// Louverance's.
pub const ULEGUERAND_RANGE: u16 = 5;
pub const ULEGUERAND_RANGE_SCENE: u64 = 0x542770cf29aa4b7d;
pub const BEARCLAW_PINNACLE: u16 = 6;
pub const BEARCLAW_PINNACLE_SCENE: u64 = 0x923bc7b7a31f0cc3;
pub const BONEYARD_GULLY: u16 = 8;
pub const BONEYARD_GULLY_SCENE: u64 = 0x9356f33c00b90005;
/// Chains of Promathia chapter 8 (checkpoint 27J), appended after Ulmia's
/// path.
pub const AL_TAIEU: u16 = 33;
pub const AL_TAIEU_SCENE: u64 = 0x031b3ec82a6c574d;
pub const GRAND_PALACE_OF_HU_XZOI: u16 = 34;
pub const GRAND_PALACE_OF_HU_XZOI_SCENE: u64 = 0xc7a1eaeff651b1d9;
pub const GARDEN_OF_RU_HMET: u16 = 35;
pub const GARDEN_OF_RU_HMET_SCENE: u64 = 0x30ca9685edd1cde0;
/// Bibiki Bay (checkpoint 27L), appended after chapter 8.
pub const BIBIKI_BAY: u16 = 4;
pub const BIBIKI_BAY_SCENE: u64 = 0x78f37a060c180929;
/// Empyreal Paradox (checkpoint 27Q), appended after Bibiki Bay.
pub const EMPYREAL_PARADOX: u16 = 36;
pub const EMPYREAL_PARADOX_SCENE: u64 = 0x76a1ec1e6dc0d412;
/// The end of the Promathia block: every landscape before this index was
/// registered by checkpoint 27Q (the 127-area `cop-working-r21` catalog).
pub const PROMATHIA_END: usize = WORKING_CATALOG_AREAS + 43;
/// The first Treasures of Aht Urhgan areas (checkpoint 28A), appended after
/// Empyreal Paradox: Aht Urhgan Whitegate and Al Zahbi.
pub const AHT_URHGAN_WHITEGATE: u16 = 50;
pub const AHT_URHGAN_WHITEGATE_SCENE: u64 = 0x9b26faa0679913c1;
pub const AL_ZAHBI: u16 = 48;
pub const AL_ZAHBI_SCENE: u64 = 0xf48572ab807fe507;
/// The first Treasures of Aht Urhgan field areas (checkpoint 28C), appended
/// after Al Zahbi: Wajaom Woodlands and Bhaflau Thickets.
pub const WAJAOM_WOODLANDS: u16 = 51;
pub const WAJAOM_WOODLANDS_SCENE: u64 = 0x86ccb0ed116d5097;
pub const BHAFLAU_THICKETS: u16 = 52;
pub const BHAFLAU_THICKETS_SCENE: u64 = 0x17a8b2d4ceb21b62;
/// The Treasures of Aht Urhgan chapter two areas (checkpoint 28D), appended
/// after Bhaflau Thickets.
pub const NASHMAU: u16 = 53;
pub const NASHMAU_SCENE: u64 = 0x248dd14c7dac4035;
pub const CAEDARVA_MIRE: u16 = 79;
pub const CAEDARVA_MIRE_SCENE: u64 = 0x352c926bcb7852d9;
pub const AYDEEWA_SUBTERRANE: u16 = 68;
pub const AYDEEWA_SUBTERRANE_SCENE: u64 = 0xe3344caeb031eabd;
pub const ALZADAAL_UNDERSEA_RUINS: u16 = 72;
pub const ALZADAAL_UNDERSEA_RUINS_SCENE: u64 = 0xad2a15e7c7923a53;
/// The Treasures of Aht Urhgan chapter three area (checkpoint 28E), appended
/// after the Alzadaal Undersea Ruins.
pub const ARRAPAGO_REEF: u16 = 54;
pub const ARRAPAGO_REEF_SCENE: u64 = 0x6e7b7a05ade7156d;
/// The Treasures of Aht Urhgan chapter four areas (checkpoint 28F),
/// appended after Arrapago Reef.
pub const MOUNT_ZHAYOLM: u16 = 61;
pub const MOUNT_ZHAYOLM_SCENE: u64 = 0x569e302b847a0476;
pub const NAVUKGO_EXECUTION_CHAMBER: u16 = 64;
pub const NAVUKGO_EXECUTION_CHAMBER_SCENE: u64 = 0xa49b45d118502e9e;
/// The Treasures of Aht Urhgan chapter five areas (checkpoint 28G),
/// appended after the Navukgo Execution Chamber.
pub const JADE_SEPULCHER: u16 = 67;
pub const JADE_SEPULCHER_SCENE: u64 = 0xfd568a1867bbb1d3;
pub const PERIQIA: u16 = 56;
pub const PERIQIA_SCENE: u64 = 0xa5638ed9d1edc5b8;
pub const TALACCA_COVE: u16 = 57;
pub const TALACCA_COVE_SCENE: u64 = 0xf096c0eb39cff404;
/// The Treasures of Aht Urhgan chapter six area (checkpoint 28H), appended
/// after Talacca Cove.
pub const NYZUL_ISLE: u16 = 77;
pub const NYZUL_ISLE_SCENE: u64 = 0xcc22496701972372;
/// Gate N5: the Windurst nation-mission areas, appended after Nyzul Isle.
pub const FULL_MOON_FOUNTAIN: u16 = 170;
pub const FULL_MOON_FOUNTAIN_SCENE: u64 = 0x9aa6178b20501fa9;
pub const TORAIMARAI_CANAL: u16 = 169;
pub const TORAIMARAI_CANAL_SCENE: u64 = 0xf73411fdd4c69c81;
/// Gate N6: the Bastok rank-9 and Windurst rank-8/9 areas, after N5's.
pub const RABAO: u16 = 247;
pub const RABAO_SCENE: u64 = 0x252747d8baf2e1eb;
pub const GUSTAV_TUNNEL: u16 = 212;
pub const GUSTAV_TUNNEL_SCENE: u64 = 0x99dacc9e54df099c;
pub const INNER_HORUTOTO_RUINS: u16 = 192;
pub const INNER_HORUTOTO_RUINS_SCENE: u64 = 0x54276002b3a228ab;
pub const OUTER_HORUTOTO_RUINS: u16 = 194;
pub const OUTER_HORUTOTO_RUINS_SCENE: u64 = 0x0fa0e35e544b8a03;
pub const BOYAHDA_TREE: u16 = 153;
pub const BOYAHDA_TREE_SCENE: u64 = 0x36611e82730db7d4;
/// Gate N5: how many nation-mission landscapes follow the Aht Urhgan block
/// (Gate N6: seven, was two).
pub const NATION_MISSION_AREAS: usize = 7;
/// re797: the Wings of the Goddess areas that follow the nation-mission
/// block (Batallia Downs [S], Rolanberry Fields [S], Sauromugue
/// Champaign [S]); re800: eight, with East Ronfaure [S], Bastok Markets [S],
/// North Gustaberg [S], Windurst Waters [S] and West Sarutabaruta [S].
pub const WINGS_AREAS: usize = 10;
pub const BATALLIA_DOWNS_S: u16 = 84;
pub const BATALLIA_DOWNS_S_SCENE: u64 = 0xc31e2a057c8e7b3d;
pub const ROLANBERRY_FIELDS_S: u16 = 91;
pub const ROLANBERRY_FIELDS_S_SCENE: u64 = 0xfdae9771c121db0a;
pub const SAUROMUGUE_CHAMPAIGN_S: u16 = 98;
pub const SAUROMUGUE_CHAMPAIGN_S_SCENE: u64 = 0x0362859b97c21c9b;
pub const EAST_RONFAURE_S: u16 = 81;
pub const EAST_RONFAURE_S_SCENE: u64 = 0x7dd79d00a7e3e2ff;
pub const BASTOK_MARKETS_S: u16 = 87;
pub const BASTOK_MARKETS_S_SCENE: u64 = 0xca89648cfba8f7e1;
pub const NORTH_GUSTABERG_S: u16 = 88;
pub const NORTH_GUSTABERG_S_SCENE: u64 = 0x42211ff86d8bad8f;
pub const WINDURST_WATERS_S: u16 = 94;
pub const WINDURST_WATERS_S_SCENE: u64 = 0xbd593fb16a7eb06b;
pub const WEST_SARUTABARUTA_S: u16 = 95;
pub const WEST_SARUTABARUTA_S_SCENE: u64 = 0x8e6a11c241542ab4;
/// re802.
pub const FORT_KARUGO_NARUGO_S: u16 = 96;
pub const FORT_KARUGO_NARUGO_S_SCENE: u64 = 0xa1b0ddd3869de6d4;
pub const CRAWLERS_NEST_S: u16 = 171;
pub const CRAWLERS_NEST_S_SCENE: u64 = 0xfa6a8304686aee0a;
/// re803: the Abyssea areas that follow the Wings of the Goddess block
/// (Abyssea - La Theine, Abyssea - Konschtat, Abyssea - Tahrongi).
pub const ABYSSEA_AREAS: usize = 3;
pub const ABYSSEA_LA_THEINE: u16 = 132;
pub const ABYSSEA_LA_THEINE_SCENE: u64 = 0xb7b6fb5207bb94d0;
pub const ABYSSEA_KONSCHTAT: u16 = 15;
pub const ABYSSEA_KONSCHTAT_SCENE: u64 = 0x662008dba944be08;
pub const ABYSSEA_TAHRONGI: u16 = 45;
pub const ABYSSEA_TAHRONGI_SCENE: u64 = 0x1f0dd30c99d36f84;
/// re806: the San d'Oria and Bastok Crystal War quests' areas that follow
/// the Abyssea block (Vunkerl Inlet [S], Grauberg [S], Garlaige Citadel
/// [S], The Eldieme Necropolis [S]).
pub const CRYSTAL_WAR_AREAS: usize = 4;
pub const VUNKERL_INLET_S: u16 = 83;
pub const VUNKERL_INLET_S_SCENE: u64 = 0xb4fbbb5c950f8eec;
pub const GRAUBERG_S: u16 = 89;
pub const GRAUBERG_S_SCENE: u64 = 0x85783f5871c89eba;
pub const GARLAIGE_CITADEL_S: u16 = 164;
pub const GARLAIGE_CITADEL_S_SCENE: u64 = 0x8e8dd97e00296c2d;
pub const ELDIEME_NECROPOLIS_S: u16 = 175;
pub const ELDIEME_NECROPOLIS_S_SCENE: u64 = 0x54eeb3ef933262d1;
/// re810: Abyssea's next six areas, after the Crystal War block (Abyssea -
/// Attohwa, Misareaux, Vunkerl, Altepa, Uleguerand and Grauberg).
pub const ABYSSEA_MORE_AREAS: usize = 6;
pub const ABYSSEA_ATTOHWA: u16 = 215;
pub const ABYSSEA_ATTOHWA_SCENE: u64 = 0x1e2e39060c4f2b9e;
pub const ABYSSEA_MISAREAUX: u16 = 216;
pub const ABYSSEA_MISAREAUX_SCENE: u64 = 0x12aa63ccda4bbcfe;
pub const ABYSSEA_VUNKERL: u16 = 217;
pub const ABYSSEA_VUNKERL_SCENE: u64 = 0xa88b305ee6a0c4ad;
pub const ABYSSEA_ALTEPA: u16 = 218;
pub const ABYSSEA_ALTEPA_SCENE: u64 = 0xa285b150047d16e9;
pub const ABYSSEA_ULEGUERAND: u16 = 253;
pub const ABYSSEA_ULEGUERAND_SCENE: u64 = 0x440e9ab468c30b2d;
pub const ABYSSEA_GRAUBERG: u16 = 254;
pub const ABYSSEA_GRAUBERG_SCENE: u64 = 0x9ac8f5f2eb4e7caa;
/// re814: the WotG mission area after the second Abyssea block (La Vaule
/// [S]).
pub const WINGS_MISSION_AREAS: usize = 1;
pub const LA_VAULE_S: u16 = 85;
pub const LA_VAULE_S_SCENE: u64 = 0x3a8c61848bd20fb5;
/// re816: Seekers of Adoulin's first areas after the WotG mission block
/// (Western and Eastern Adoulin, Yahse Hunting Grounds, Ceizak
/// Battlegrounds).
pub const ADOULIN_AREAS: usize = 4;
pub const WESTERN_ADOULIN: u16 = 256;
pub const WESTERN_ADOULIN_SCENE: u64 = 0x8dc17417d13645ed;
pub const EASTERN_ADOULIN: u16 = 257;
pub const EASTERN_ADOULIN_SCENE: u64 = 0x1f2331901736f83b;
pub const YAHSE_HUNTING_GROUNDS: u16 = 260;
pub const YAHSE_HUNTING_GROUNDS_SCENE: u64 = 0xa2a27d6e8a49ea00;
pub const CEIZAK_BATTLEGROUNDS: u16 = 261;
pub const CEIZAK_BATTLEGROUNDS_SCENE: u64 = 0x2b14cb951c4721f0;
/// re839: the WotG instances and Seekers of Adoulin areas the blocked
/// story gates wait for, after the first Adoulin block.
pub const GATE_AREAS: usize = 6;
pub const EVERBLOOM_HOLLOW: u16 = 86;
pub const EVERBLOOM_HOLLOW_SCENE: u64 = 0x7b2bb982a4b49ba0;
pub const RUHOTZ_SILVERMINES: u16 = 93;
pub const RUHOTZ_SILVERMINES_SCENE: u64 = 0x0795b6c40a6a2e6e;
pub const GHOYUS_REVERIE: u16 = 129;
pub const GHOYUS_REVERIE_SCENE: u64 = 0xb3051043e6288ad3;
pub const RALA_WATERWAYS: u16 = 258;
pub const RALA_WATERWAYS_SCENE: u64 = 0xf0ca744986e204b8;
pub const YORCIA_WEALD: u16 = 263;
pub const YORCIA_WEALD_SCENE: u64 = 0x3318bca037f12688;
pub const CIRDAS_CAVERNS: u16 = 270;
pub const CIRDAS_CAVERNS_SCENE: u64 = 0xcfbeff3d36d7ad5c;
/// re847: The Celennia Memorial Library (SoA 2-5-1).
pub const LIBRARY_AREAS: usize = 1;
pub const CELENNIA_MEMORIAL_LIBRARY: u16 = 284;
pub const CELENNIA_MEMORIAL_LIBRARY_SCENE: u64 = 0xc19cd4283f54255e;
/// re855: Beaucedine Glacier [S] (WotG mission 17); re860: Xarcabard [S].
pub const GLACIER_AREAS: usize = 2;
pub const BEAUCEDINE_GLACIER_S: u16 = 136;
pub const BEAUCEDINE_GLACIER_S_SCENE: u64 = 0x14cd65eb5a99a1e7;
pub const XARCABARD_S: u16 = 137;
pub const XARCABARD_S_SCENE: u64 = 0xa7477ca466b8184d;
/// re871: Rala Waterways [U] (SoA 2-7-1's instance), Sih Gates and Foret
/// de Hennetiel (3-3-3, reached from Ceizak Battlegrounds through Sih
/// Gates).
pub const SEEKERS_AREAS: usize = 3;
pub const RALA_WATERWAYS_U: u16 = 259;
pub const RALA_WATERWAYS_U_SCENE: u64 = 0x8b7cfaef9d4474b0;
pub const SIH_GATES: u16 = 268;
pub const SIH_GATES_SCENE: u64 = 0x89f991a299df9c1f;
pub const FORET_DE_HENNETIEL: u16 = 262;
pub const FORET_DE_HENNETIEL_SCENE: u64 = 0x40dd59207005d6aa;
/// re905: Castle Zvahl Baileys [S], beyond Xarcabard [S].
pub const ZVAHL_AREAS: usize = 1;
pub const CASTLE_ZVAHL_BAILEYS_S: u16 = 138;
pub const CASTLE_ZVAHL_BAILEYS_S_SCENE: u64 = 0x70661fb08494d20a;
/// re911: Kamihr Drifts and Woh Gates (SoA 3-6), Castle Zvahl Keep [S].
pub const FRONTIER_AREAS: usize = 3;
pub const KAMIHR_DRIFTS: u16 = 267;
pub const KAMIHR_DRIFTS_SCENE: u64 = 0xf827de620412acc7;
pub const WOH_GATES: u16 = 273;
pub const WOH_GATES_SCENE: u64 = 0xf5a53b53846747ad;
pub const CASTLE_ZVAHL_KEEP_S: u16 = 155;
pub const CASTLE_ZVAHL_KEEP_S_SCENE: u64 = 0x34ddeaf7735b4722;
/// Throne Room [S] (WotG mission 37), Beadeaux [S] (the Bastok Crystal War
/// quests) and Cirdas Caverns [U] (SoA 3-6-3).
pub const GATE_STORY_AREAS: usize = 3;
pub const THRONE_ROOM_S: u16 = 156;
pub const THRONE_ROOM_S_SCENE: u64 = 0x1a13f75c6903c48a;
pub const BEADEAUX_S: u16 = 92;
pub const BEADEAUX_S_SCENE: u64 = 0xa781c61e16434e54;
pub const CIRDAS_CAVERNS_U: u16 = 271;
pub const CIRDAS_CAVERNS_U_SCENE: u64 = 0x03663983522480e5;
/// The original and Zilart dungeons no earlier gate registered.
pub const DUNGEON_AREAS: usize = 7;
pub const DRAGONS_AERY: u16 = 154;
pub const DRAGONS_AERY_SCENE: u64 = 0xfb582a4cb388754a;
pub const SEA_SERPENT_GROTTO: u16 = 176;
pub const SEA_SERPENT_GROTTO_SCENE: u64 = 0x2ca456a2acb0457b;
pub const DANGRUF_WADI: u16 = 191;
pub const DANGRUF_WADI_SCENE: u64 = 0xd83340871562f3a8;
pub const GUSGEN_MINES: u16 = 196;
pub const GUSGEN_MINES_SCENE: u64 = 0xd39e9bfb6df34b71;
pub const MAZE_OF_SHAKHRAMI: u16 = 198;
pub const MAZE_OF_SHAKHRAMI_SCENE: u64 = 0xdb77efd21f8c7749;
pub const IFRITS_CAULDRON: u16 = 205;
pub const IFRITS_CAULDRON_SCENE: u64 = 0x549b8d0843c38d6f;
pub const LABYRINTH_OF_ONZOZO: u16 = 213;
pub const LABYRINTH_OF_ONZOZO_SCENE: u64 = 0x2d1148a99915709b;
/// The six Cloisters of the avatars: the four Summoner's artifact quests
/// are fought in, then Flames and Tides.
pub const CLOISTER_AREAS: usize = 6;
pub const CLOISTER_OF_TREMORS: u16 = 209;
pub const CLOISTER_OF_TREMORS_SCENE: u64 = 0xb28b6152a22d29ff;
pub const CLOISTER_OF_GALES: u16 = 201;
pub const CLOISTER_OF_GALES_SCENE: u64 = 0xd46aa6f54f858612;
pub const CLOISTER_OF_STORMS: u16 = 202;
pub const CLOISTER_OF_STORMS_SCENE: u64 = 0xaefa570d7e2552db;
pub const CLOISTER_OF_FROST: u16 = 203;
pub const CLOISTER_OF_FROST_SCENE: u64 = 0x7703144a291cddc7;
pub const CLOISTER_OF_FLAMES: u16 = 207;
pub const CLOISTER_OF_FLAMES_SCENE: u64 = 0xb22f370cadeba902;
pub const CLOISTER_OF_TIDES: u16 = 211;
pub const CLOISTER_OF_TIDES_SCENE: u64 = 0xf518ea05d3f7a18f;
/// Halvung, Mamook, Castle Oztroja [S], Ve'Lugannon Palace and the Shrine
/// of Ru'Avitau, plain areas with no population.
pub const PLAIN_AREAS: usize = 5;
pub const HALVUNG: u16 = 62;
pub const HALVUNG_SCENE: u64 = 0xf43e296c3b294345;
pub const MAMOOK: u16 = 65;
pub const MAMOOK_SCENE: u64 = 0x5b462da2d4977666;
pub const CASTLE_OZTROJA_S: u16 = 99;
pub const CASTLE_OZTROJA_S_SCENE: u64 = 0x03a60e2026e21ab1;
pub const VELUGANNON_PALACE: u16 = 177;
pub const VELUGANNON_PALACE_SCENE: u64 = 0x37d9de8b61c0946c;
pub const SHRINE_OF_RUAVITAU: u16 = 178;
pub const SHRINE_OF_RUAVITAU_SCENE: u64 = 0x8fc59f5f0eff73b7;
/// The ten original Dynamis areas (`crate::dynamis`).
pub const DYNAMIS_AREAS: usize = 10;
pub const DYNAMIS_SAN_DORIA: u16 = 185;
pub const DYNAMIS_SAN_DORIA_SCENE: u64 = 0xd7a661f6a7997ef6;
pub const DYNAMIS_BASTOK: u16 = 186;
pub const DYNAMIS_BASTOK_SCENE: u64 = 0x5c15991e7a4df432;
pub const DYNAMIS_WINDURST: u16 = 187;
pub const DYNAMIS_WINDURST_SCENE: u64 = 0x7b48559195003d1c;
pub const DYNAMIS_JEUNO: u16 = 188;
pub const DYNAMIS_JEUNO_SCENE: u64 = 0xbf25a22c2bb51e89;
pub const DYNAMIS_BEAUCEDINE: u16 = 134;
pub const DYNAMIS_BEAUCEDINE_SCENE: u64 = 0xbd106f50fa8adf03;
pub const DYNAMIS_XARCABARD: u16 = 135;
pub const DYNAMIS_XARCABARD_SCENE: u64 = 0x32e33610e34493ce;
pub const DYNAMIS_VALKURM: u16 = 39;
pub const DYNAMIS_VALKURM_SCENE: u64 = 0xdd669a00b8fcc268;
pub const DYNAMIS_BUBURIMU: u16 = 40;
pub const DYNAMIS_BUBURIMU_SCENE: u64 = 0xe8f5fe24d2001f4a;
pub const DYNAMIS_QUFIM: u16 = 41;
pub const DYNAMIS_QUFIM_SCENE: u64 = 0x74909721efc8aa98;
pub const DYNAMIS_TAVNAZIA: u16 = 42;
pub const DYNAMIS_TAVNAZIA_SCENE: u64 = 0xc131a18b99595d3e;
/// Limbus's two areas (`crate::limbus`).
pub const LIMBUS_AREAS: usize = 2;
pub const TEMENOS: u16 = 37;
pub const TEMENOS_SCENE: u64 = 0x22d70fa939f51901;
pub const APOLLYON: u16 = 38;
pub const APOLLYON_SCENE: u64 = 0x3e69bbcdcbc6747f;
/// Seekers of Adoulin 4-2's summit (`crate::soa::chapter_four`).
pub const SUMMIT_AREAS: usize = 1;
pub const MOUNT_KAMIHR: u16 = 282;
pub const MOUNT_KAMIHR_SCENE: u64 = 0xd4b3088a43197e54;
/// The level-99 areas (`crate::escha`).
pub const LEVEL_99_AREAS: usize = 4;
pub const ESCHA_ZITAH: u16 = 288;
pub const ESCHA_ZITAH_SCENE: u64 = 0x588945658f098e23;
pub const ESCHA_RUAUN: u16 = 289;
pub const ESCHA_RUAUN_SCENE: u64 = 0x3a9ba95dd175dcc1;
pub const REISENJIMA: u16 = 291;
pub const REISENJIMA_SCENE: u64 = 0x6fec36ea0abe1989;
pub const WALK_OF_ECHOES: u16 = 182;
pub const WALK_OF_ECHOES_SCENE: u64 = 0xe256c07ef5e646c0;
/// The Assault instance areas (`crate::assault`).
pub const ASSAULT_AREAS: usize = 4;
pub const LEUJAOAM_SANCTUM: u16 = 69;
pub const LEUJAOAM_SANCTUM_SCENE: u64 = 0xd66b54ca9848d6e8;
pub const LEBROS_CAVERN: u16 = 63;
pub const LEBROS_CAVERN_SCENE: u64 = 0x2bf66fee56ec9306;
pub const MAMOOL_JA_TRAINING_GROUNDS: u16 = 66;
pub const MAMOOL_JA_TRAINING_GROUNDS_SCENE: u64 = 0xe5369eb4dbb181b2;
pub const ILRUSI_ATOLL: u16 = 55;
pub const ILRUSI_ATOLL_SCENE: u64 = 0x7c990da6498fff9e;
pub fn validate(area: &Definition) -> Result<(), String> {
    let binding = area.binding();
    if let Some(expected) = VERIFIED.iter().find(|d| d.area == binding.area_ordinal) {
        if binding.scene != expected.scene {
            return Err(format!("Area {} uses landscape {:016x}; verified {} is {:016x}. NPC names do not verify geometry. Preserve the profile and use an explicit landscape migration.", binding.area_ordinal, binding.scene, expected.source, expected.scene));
        }
    }
    Ok(())
}

/// The upward-Y content key of a zone file: what an unlisted file's areas
/// and bundles are keyed by.
pub fn content_key(bytes: &[u8]) -> u64 {
    crate::area::fingerprint(bytes)
        ^ crate::area::fingerprint(b"FFXI engine world: upward Y reflection v1")
}

/// The verified landscape whose source the install path `path` names (an
/// install-relative path or one under the install's root).
pub fn verified_at(path: &std::path::Path) -> Option<&'static Landscape> {
    let path = path.to_string_lossy().replace('\\', "/");
    VERIFIED.iter().find(|d| {
        path == d.source
            || path
                .strip_suffix(d.source)
                .is_some_and(|head| head.ends_with('/'))
    })
}

/// The scene key a zone file is baked under, and whether the file differs
/// from the one its key was verified against. A verified landscape keeps
/// its key on every client: the rules, the area files and the saves name
/// it, and a later client may revise the file (its geometry is then
/// checked as baked, `Definition::validate_scene`). Any other file is
/// keyed by its contents.
pub fn zone_key(path: &std::path::Path, bytes: &[u8]) -> (u64, bool) {
    let content = content_key(bytes);
    match verified_at(path) {
        Some(d) => (d.scene, d.scene != content),
        None => (content, false),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_verified_landscape_keeps_its_key_when_its_file_changes() {
        let d = &VERIFIED[0];
        let changed = b"a later client's revision of the zone file";
        assert_eq!(
            zone_key(std::path::Path::new(d.source), changed),
            (d.scene, true)
        );
        let under_root = format!("/path/to/FINAL FANTASY XI/{}", d.source);
        assert_eq!(
            zone_key(std::path::Path::new(&under_root), changed).0,
            d.scene
        );
        let windows = under_root.replace('/', "\\");
        assert_eq!(zone_key(std::path::Path::new(&windows), changed).0, d.scene);
        // Only a whole path component matches.
        let longer = format!("X{}", d.source);
        assert_eq!(
            verified_at(std::path::Path::new(&longer)).map(|d| d.area),
            None
        );
        // An unlisted file is keyed by its contents.
        let room = std::path::Path::new("ROM/999/1.DAT");
        assert_eq!(zone_key(room, changed), (content_key(changed), false));
    }
    #[test]
    fn owned_verified_landscape_sources_match_baked_coordinate_identities() {
        let Some(root) = owned_tests::reference() else {
            return;
        };
        let reflection = crate::area::fingerprint(b"FFXI engine world: upward Y reflection v1");
        for def in VERIFIED {
            let bytes = std::fs::read(std::path::Path::new(&root).join(def.source)).unwrap();
            assert_eq!(
                crate::area::fingerprint(&bytes) ^ reflection,
                def.scene,
                "area {}: {}",
                def.area,
                def.source
            );
        }
    }
    #[test]
    fn registry_has_unique_areas_scenes_and_sources_including_norg() {
        assert_eq!(VERIFIED.len(), 235);
        let mut areas = std::collections::BTreeSet::new();
        let mut scenes = std::collections::BTreeSet::new();
        let mut sources = std::collections::BTreeSet::new();
        for d in VERIFIED {
            assert!(areas.insert(d.area), "duplicate area {}", d.area);
            assert!(scenes.insert(d.scene), "duplicate scene {:016x}", d.scene);
            assert!(sources.insert(d.source), "duplicate source {}", d.source);
        }
        assert_eq!(working_catalog().len(), 84);
        assert!(working_catalog().iter().all(|d| d.area != NORG));
        let norg = VERIFIED.iter().find(|d| d.area == NORG).unwrap();
        assert_eq!(norg.scene, 0x44550a41d8bd021a);
        assert_eq!(norg.source, "ROM2/0/27.DAT");
    }
    #[test]
    fn zilart_landscapes_follow_norg_outside_the_working_catalog() {
        let expected = [
            (DEN_OF_RANCOR, 0x7faa47c340f30906, "ROM2/12/110.DAT"),
            (CHAMBER_OF_ORACLES, 0x9abccfa40a5ffba6, "ROM2/0/11.DAT"),
            (RO_MAEVE, 0xa6e6c8687c712ceb, "ROM2/0/3.DAT"),
            (HALL_OF_THE_GODS, 0x99b1d2af66a426db, "ROM2/21/114.DAT"),
            (RU_AUN_GARDENS, 0x9f513acfd6b85ed1, "ROM2/12/107.DAT"),
            (CELESTIAL_NEXUS, 0xa2a08957bbdfc4ae, "ROM2/12/115.DAT"),
        ];
        assert_eq!(VERIFIED[WORKING_CATALOG_AREAS].area, NORG);
        for (i, (area, scene, source)) in expected.into_iter().enumerate() {
            let d = VERIFIED[WORKING_CATALOG_AREAS + 1 + i];
            assert_eq!((d.area, d.scene, d.source), (area, scene, source));
            assert!(working_catalog().iter().all(|w| w.area != area));
        }
        assert_eq!(
            [160, 168, 122, 251, 130, 181],
            expected.map(|(area, _, _)| area)
        );
    }
    #[test]
    fn zitah_and_promyvion_landscapes_follow_the_zilart_areas() {
        let expected = [
            (SANCTUARY_OF_ZITAH, 0x14233634f47c6dd8, "ROM2/0/2.DAT"),
            (PROMYVION_HOLLA, 0xab275439e5a52201, "ROM3/0/15.DAT"),
            (PROMYVION_DEM, 0x9c313bebae1070a4, "ROM3/0/17.DAT"),
            (PROMYVION_MEA, 0xf750ea3206958f3e, "ROM3/0/19.DAT"),
        ];
        // Norg, then the six Zilart areas, then these four.
        assert_eq!(VERIFIED[WORKING_CATALOG_AREAS + 6].area, CELESTIAL_NEXUS);
        for (i, (area, scene, source)) in expected.into_iter().enumerate() {
            let d = VERIFIED[WORKING_CATALOG_AREAS + 7 + i];
            assert_eq!((d.area, d.scene, d.source), (area, scene, source));
            assert!(working_catalog().iter().all(|w| w.area != area));
        }
        assert_eq!([121, 16, 18, 20], expected.map(|(area, _, _)| area));
        assert_eq!(PROMATHIA_END, WORKING_CATALOG_AREAS + 43);
    }
    #[test]
    fn behemoths_dominion_follows_the_promyvions() {
        let d = VERIFIED[WORKING_CATALOG_AREAS + 11];
        assert_eq!(VERIFIED[WORKING_CATALOG_AREAS + 10].area, PROMYVION_MEA);
        assert_eq!(
            (d.area, d.scene, d.source),
            (127, 0x0ee3c4a6239cad0b, "ROM/1/3.DAT")
        );
        assert_eq!(
            (BEHEMOTHS_DOMINION, BEHEMOTHS_DOMINION_SCENE),
            (d.area, d.scene)
        );
        assert!(working_catalog().iter().all(|w| w.area != d.area));
        // Its tileset neighbour Qufim Island keeps its own landscape.
        let qufim = VERIFIED.iter().find(|v| v.area == 126).unwrap();
        assert_ne!((qufim.scene, qufim.source), (d.scene, d.source));
    }
    #[test]
    fn battlefield_arenas_follow_behemoths_dominion() {
        assert_eq!(
            VERIFIED[WORKING_CATALOG_AREAS + 11].area,
            BEHEMOTHS_DOMINION
        );
        let expected = [
            (179, 0xd5898ee7f4098e13, "ROM2/0/16.DAT"),
            (180, 0x88eed02c20ee6738, "ROM2/12/114.DAT"),
            (29, 0x1051cae11c7abead, "ROM3/0/28.DAT"),
        ];
        for (i, (area, scene, source)) in expected.into_iter().enumerate() {
            let d = VERIFIED[WORKING_CATALOG_AREAS + 12 + i];
            assert_eq!((d.area, d.scene, d.source), (area, scene, source));
            assert!(working_catalog().iter().all(|w| w.area != area));
        }
        assert_eq!(
            [STELLAR_FULCRUM, LALOFF_AMPHITHEATER, RIVERNE_B01],
            expected.map(|(area, _, _)| area)
        );
        assert_eq!(
            [
                STELLAR_FULCRUM_SCENE,
                LALOFF_AMPHITHEATER_SCENE,
                RIVERNE_B01_SCENE
            ],
            expected.map(|(_, scene, _)| scene)
        );
    }
    #[test]
    fn promathia_landscapes_follow_the_zilart_arenas() {
        assert_eq!(VERIFIED[WORKING_CATALOG_AREAS + 14].area, RIVERNE_B01);
        let expected = [
            (26, 0x6236b0bf011f284c, "ROM3/0/25.DAT"),
            (24, 0x78aa4dec15b1c9c9, "ROM3/0/23.DAT"),
        ];
        for (i, (area, scene, source)) in expected.into_iter().enumerate() {
            let d = VERIFIED[WORKING_CATALOG_AREAS + 15 + i];
            assert_eq!((d.area, d.scene, d.source), (area, scene, source));
            assert!(working_catalog().iter().all(|w| w.area != area));
        }
        assert_eq!(
            [
                (TAVNAZIAN_SAFEHOLD, TAVNAZIAN_SAFEHOLD_SCENE),
                (LUFAISE_MEADOWS, LUFAISE_MEADOWS_SCENE)
            ],
            expected.map(|(area, scene, _)| (area, scene))
        );
        assert_eq!(PROMATHIA_END, WORKING_CATALOG_AREAS + 43);
        // Misareaux Coast (ordinal 25, ROM3/0/24.DAT) shares Lufaise's `f_ta`
        // tag; it is registered separately (27D), never as Lufaise.
        let misareaux = VERIFIED.iter().find(|d| d.area == 25).unwrap();
        assert_eq!(misareaux.source, "ROM3/0/24.DAT");
        assert_ne!(misareaux.scene, LUFAISE_MEADOWS_SCENE);
    }
    #[test]
    fn the_spires_follow_lufaise_and_are_not_their_promyvions() {
        let expected = [
            (SPIRE_OF_HOLLA, SPIRE_OF_HOLLA_SCENE, "ROM3/0/16.DAT"),
            (SPIRE_OF_DEM, SPIRE_OF_DEM_SCENE, "ROM3/0/18.DAT"),
            (SPIRE_OF_MEA, SPIRE_OF_MEA_SCENE, "ROM3/0/20.DAT"),
        ];
        assert_eq!(VERIFIED[WORKING_CATALOG_AREAS + 16].area, LUFAISE_MEADOWS);
        for (i, (area, scene, source)) in expected.into_iter().enumerate() {
            let d = VERIFIED[WORKING_CATALOG_AREAS + 17 + i];
            assert_eq!((d.area, d.scene, d.source), (area, scene, source));
            assert!(working_catalog().iter().all(|w| w.area != area));
            // The Spire is the ordinal after its Promyvion (same header tag,
            // the next DAT), never the Promyvion itself.
            let promyvion = VERIFIED.iter().find(|v| v.area == area - 1).unwrap();
            assert_ne!(promyvion.scene, scene);
            let next = |s: &str| {
                let (dir, n) = s.trim_end_matches(".DAT").rsplit_once('/').unwrap();
                format!("{dir}/{}.DAT", n.parse::<u32>().unwrap() + 1)
            };
            assert_eq!(next(promyvion.source), source);
        }
        assert_eq!(PROMATHIA_END, WORKING_CATALOG_AREAS + 43);
    }
    #[test]
    fn chapter_two_follows_the_spires_and_is_not_its_tag_siblings() {
        let expected = [
            (MISAREAUX_COAST, MISAREAUX_COAST_SCENE, "ROM3/0/24.DAT"),
            (
                PHOMIUNA_AQUEDUCTS,
                PHOMIUNA_AQUEDUCTS_SCENE,
                "ROM3/0/26.DAT",
            ),
            (RIVERNE_A01, RIVERNE_A01_SCENE, "ROM3/0/29.DAT"),
            (MONARCH_LINN, MONARCH_LINN_SCENE, "ROM3/0/30.DAT"),
        ];
        assert_eq!(VERIFIED[WORKING_CATALOG_AREAS + 19].area, SPIRE_OF_MEA);
        for (i, (area, scene, source)) in expected.into_iter().enumerate() {
            let d = VERIFIED[WORKING_CATALOG_AREAS + 20 + i];
            assert_eq!((d.area, d.scene, d.source), (area, scene, source));
            assert!(working_catalog().iter().all(|w| w.area != area));
            // Slot 100 + ordinal is DAT ordinal - 1 in ROM3/0.
            assert_eq!(source, format!("ROM3/0/{}.DAT", area - 1));
        }
        // Tag siblings: Misareaux is not Lufaise (f_ta), Riverne A01 and
        // Monarch Linn are not Riverne B01 (d_ba).
        for (a, b) in [
            (MISAREAUX_COAST_SCENE, LUFAISE_MEADOWS_SCENE),
            (RIVERNE_A01_SCENE, RIVERNE_B01_SCENE),
            (MONARCH_LINN_SCENE, RIVERNE_B01_SCENE),
            (RIVERNE_A01_SCENE, MONARCH_LINN_SCENE),
        ] {
            assert_ne!(a, b);
        }
        assert_eq!(PROMATHIA_END, WORKING_CATALOG_AREAS + 43);
    }
    #[test]
    fn chapter_three_follows_chapter_two_and_is_not_its_tag_siblings() {
        let expected = [
            (CARPENTERS_LANDING, CARPENTERS_LANDING_SCENE, "ROM3/0/1.DAT"),
            (ATTOHWA_CHASM, ATTOHWA_CHASM_SCENE, "ROM3/0/6.DAT"),
            (PSOXJA, PSOXJA_SCENE, "ROM3/0/8.DAT"),
            (SHROUDED_MAW, SHROUDED_MAW_SCENE, "ROM3/0/9.DAT"),
        ];
        assert_eq!(VERIFIED[WORKING_CATALOG_AREAS + 23].area, MONARCH_LINN);
        for (i, (area, scene, source)) in expected.into_iter().enumerate() {
            let d = VERIFIED[WORKING_CATALOG_AREAS + 24 + i];
            assert_eq!((d.area, d.scene, d.source), (area, scene, source));
            assert!(working_catalog().iter().all(|w| w.area != area));
            // Slot 100 + ordinal is DAT ordinal - 1 in ROM3/0.
            assert_eq!(source, format!("ROM3/0/{}.DAT", area - 1));
        }
        // Pso'Xja and The Shrouded Maw share the `d_ga` tag; they are told
        // apart by hash, size, scene and name table.
        assert_ne!(PSOXJA_SCENE, SHROUDED_MAW_SCENE);
        assert_eq!(PROMATHIA_END, WORKING_CATALOG_AREAS + 43);
    }
    #[test]
    fn chapter_four_follows_chapter_three_and_is_not_its_tag_siblings() {
        let expected = [
            (SACRARIUM, SACRARIUM_SCENE, "ROM3/0/27.DAT"),
            (SEALIONS_DEN, SEALIONS_DEN_SCENE, "ROM3/0/31.DAT"),
        ];
        assert_eq!(VERIFIED[WORKING_CATALOG_AREAS + 27].area, SHROUDED_MAW);
        for (i, (area, scene, source)) in expected.into_iter().enumerate() {
            let d = VERIFIED[WORKING_CATALOG_AREAS + 28 + i];
            assert_eq!((d.area, d.scene, d.source), (area, scene, source));
            assert!(working_catalog().iter().all(|w| w.area != area));
            assert_eq!(source, format!("ROM3/0/{}.DAT", area - 1));
        }
        // The Sacrarium shares Phomiuna Aqueducts' `d_re` tag; it is told apart
        // by hash, size, scene and name table.
        assert_ne!(SACRARIUM_SCENE, PHOMIUNA_AQUEDUCTS_SCENE);
        assert_eq!(PROMATHIA_END, WORKING_CATALOG_AREAS + 43);
    }
    #[test]
    fn chapter_five_follows_chapter_four_and_its_tag_siblings_differ() {
        let expected = [
            (PROMYVION_VAHZL, PROMYVION_VAHZL_SCENE, "ROM3/0/21.DAT"),
            (SPIRE_OF_VAHZL, SPIRE_OF_VAHZL_SCENE, "ROM3/0/22.DAT"),
        ];
        assert_eq!(VERIFIED[WORKING_CATALOG_AREAS + 29].area, SEALIONS_DEN);
        for (i, (area, scene, source)) in expected.into_iter().enumerate() {
            let d = VERIFIED[WORKING_CATALOG_AREAS + 30 + i];
            assert_eq!((d.area, d.scene, d.source), (area, scene, source));
            assert!(working_catalog().iter().all(|w| w.area != area));
            assert_eq!(source, format!("ROM3/0/{}.DAT", area - 1));
        }
        // Promyvion - Vahzl and its Spire share the `d_va` tag; the Spire of
        // Vahzl is not the other Spires either (one geometry set, own scene).
        assert_ne!(PROMYVION_VAHZL_SCENE, SPIRE_OF_VAHZL_SCENE);
        for other in [SPIRE_OF_HOLLA_SCENE, SPIRE_OF_DEM_SCENE, SPIRE_OF_MEA_SCENE] {
            assert_ne!(SPIRE_OF_VAHZL_SCENE, other);
        }
        assert_eq!(PROMATHIA_END, WORKING_CATALOG_AREAS + 43);
    }
    #[test]
    fn louverance_follows_chapter_five_and_its_tag_siblings_differ() {
        let expected = [
            (OLDTON_MOVALPOLOS, OLDTON_MOVALPOLOS_SCENE, "ROM3/0/10.DAT"),
            (NEWTON_MOVALPOLOS, NEWTON_MOVALPOLOS_SCENE, "ROM3/0/11.DAT"),
            (MINE_SHAFT, MINE_SHAFT_SCENE, "ROM3/0/12.DAT"),
        ];
        assert_eq!(VERIFIED[WORKING_CATALOG_AREAS + 31].area, SPIRE_OF_VAHZL);
        for (i, (area, scene, source)) in expected.into_iter().enumerate() {
            let d = VERIFIED[WORKING_CATALOG_AREAS + 32 + i];
            assert_eq!((d.area, d.scene, d.source), (area, scene, source));
            assert!(working_catalog().iter().all(|w| w.area != area));
            assert_eq!(source, format!("ROM3/0/{}.DAT", area - 1));
        }
        // The three share the `d_go` tag; they are told apart by hash, size,
        // scene and name table.
        let scenes = expected.map(|(_, s, _)| s);
        assert!(scenes[0] != scenes[1] && scenes[1] != scenes[2] && scenes[0] != scenes[2]);
        assert_eq!(PROMATHIA_END, WORKING_CATALOG_AREAS + 43);
    }
    #[test]
    fn ulmia_follows_louverance_and_its_tag_siblings_differ() {
        let expected = [
            (ULEGUERAND_RANGE, ULEGUERAND_RANGE_SCENE, "ROM3/0/4.DAT"),
            (BEARCLAW_PINNACLE, BEARCLAW_PINNACLE_SCENE, "ROM3/0/5.DAT"),
            (BONEYARD_GULLY, BONEYARD_GULLY_SCENE, "ROM3/0/7.DAT"),
        ];
        assert_eq!(VERIFIED[WORKING_CATALOG_AREAS + 34].area, MINE_SHAFT);
        for (i, (area, scene, source)) in expected.into_iter().enumerate() {
            let d = VERIFIED[WORKING_CATALOG_AREAS + 35 + i];
            assert_eq!((d.area, d.scene, d.source), (area, scene, source));
            assert!(working_catalog().iter().all(|w| w.area != area));
            assert_eq!(source, format!("ROM3/0/{}.DAT", area - 1));
        }
        // Uleguerand and Bearclaw share the `f_xa` tag, Boneyard and Attohwa
        // Chasm the `f_el` tag; they are told apart by hash, size, scene and
        // name table.
        assert_ne!(ULEGUERAND_RANGE_SCENE, BEARCLAW_PINNACLE_SCENE);
        assert_ne!(BONEYARD_GULLY_SCENE, ATTOHWA_CHASM_SCENE);
        assert_eq!(PROMATHIA_END, WORKING_CATALOG_AREAS + 43);
    }
    #[test]
    fn chapter_eight_follows_ulmia_and_its_tag_siblings_differ() {
        let expected = [
            (AL_TAIEU, AL_TAIEU_SCENE, "ROM3/0/32.DAT"),
            (
                GRAND_PALACE_OF_HU_XZOI,
                GRAND_PALACE_OF_HU_XZOI_SCENE,
                "ROM3/0/33.DAT",
            ),
            (GARDEN_OF_RU_HMET, GARDEN_OF_RU_HMET_SCENE, "ROM3/0/34.DAT"),
        ];
        assert_eq!(VERIFIED[WORKING_CATALOG_AREAS + 37].area, BONEYARD_GULLY);
        for (i, (area, scene, source)) in expected.into_iter().enumerate() {
            let d = VERIFIED[WORKING_CATALOG_AREAS + 38 + i];
            assert_eq!((d.area, d.scene, d.source), (area, scene, source));
            assert!(working_catalog().iter().all(|w| w.area != area));
            assert_eq!(source, format!("ROM3/0/{}.DAT", area - 1));
        }
        // Hu'Xzoi and Ru'Hmet share the `d_si` tag (with Empyreal Paradox,
        // registered after Bibiki Bay in 27Q); they are told apart by hash,
        // size, scene and name table.
        assert_ne!(GRAND_PALACE_OF_HU_XZOI_SCENE, GARDEN_OF_RU_HMET_SCENE);
        assert_ne!(EMPYREAL_PARADOX_SCENE, GARDEN_OF_RU_HMET_SCENE);
        assert_eq!(PROMATHIA_END, WORKING_CATALOG_AREAS + 43);
    }
    #[test]
    fn bibiki_bay_follows_chapter_eight_and_the_ships_stay_out() {
        assert_eq!(VERIFIED[WORKING_CATALOG_AREAS + 40].area, GARDEN_OF_RU_HMET);
        let d = VERIFIED[WORKING_CATALOG_AREAS + 41];
        assert_eq!(
            (d.area, d.scene, d.source),
            (BIBIKI_BAY, BIBIKI_BAY_SCENE, "ROM3/0/3.DAT")
        );
        assert!(working_catalog().iter().all(|w| w.area != BIBIKI_BAY));
        // The Phanauet barge and the Manaclipper (ordinals 1 and 3) do not
        // parse and are never registered.
        assert!(VERIFIED.iter().all(|d| d.area != 1 && d.area != 3));
        assert_eq!(PROMATHIA_END, WORKING_CATALOG_AREAS + 43);
    }
    #[test]
    fn empyreal_paradox_follows_bibiki_bay() {
        assert_eq!(VERIFIED[WORKING_CATALOG_AREAS + 41].area, BIBIKI_BAY);
        let d = VERIFIED[WORKING_CATALOG_AREAS + 42];
        assert_eq!(
            (d.area, d.scene, d.source),
            (EMPYREAL_PARADOX, EMPYREAL_PARADOX_SCENE, "ROM3/0/35.DAT")
        );
        assert_eq!(d.source, format!("ROM3/0/{}.DAT", d.area - 1));
        assert!(working_catalog().iter().all(|w| w.area != EMPYREAL_PARADOX));
        assert_eq!(PROMATHIA_END, WORKING_CATALOG_AREAS + 43);
    }
    #[test]
    fn aht_urhgan_landscapes_follow_empyreal_paradox() {
        assert_eq!(VERIFIED[PROMATHIA_END - 1].area, EMPYREAL_PARADOX);
        let expected = [
            (50, 0x9b26faa0679913c1, "ROM4/0/3.DAT"),
            (48, 0xf48572ab807fe507, "ROM4/0/2.DAT"),
            (51, 0x86ccb0ed116d5097, "ROM4/1/99.DAT"),
            (52, 0x17a8b2d4ceb21b62, "ROM4/7/55.DAT"),
            (53, 0x248dd14c7dac4035, "ROM4/0/6.DAT"),
            (79, 0x352c926bcb7852d9, "ROM4/0/32.DAT"),
            (68, 0xe3344caeb031eabd, "ROM4/0/21.DAT"),
            (72, 0xad2a15e7c7923a53, "ROM4/0/25.DAT"),
            (54, 0x6e7b7a05ade7156d, "ROM4/0/7.DAT"),
            (61, MOUNT_ZHAYOLM_SCENE, "ROM4/0/14.DAT"),
            (64, NAVUKGO_EXECUTION_CHAMBER_SCENE, "ROM4/0/17.DAT"),
            (67, JADE_SEPULCHER_SCENE, "ROM4/0/20.DAT"),
            (56, PERIQIA_SCENE, "ROM4/0/9.DAT"),
            (57, TALACCA_COVE_SCENE, "ROM4/0/10.DAT"),
            (77, NYZUL_ISLE_SCENE, "ROM4/0/30.DAT"),
        ];
        for (i, (area, scene, source)) in expected.into_iter().enumerate() {
            let d = VERIFIED[PROMATHIA_END + i];
            assert_eq!((d.area, d.scene, d.source), (area, scene, source));
            assert!(working_catalog().iter().all(|w| w.area != area));
        }
        assert_eq!(
            [
                (AHT_URHGAN_WHITEGATE, AHT_URHGAN_WHITEGATE_SCENE),
                (AL_ZAHBI, AL_ZAHBI_SCENE),
                (WAJAOM_WOODLANDS, WAJAOM_WOODLANDS_SCENE),
                (BHAFLAU_THICKETS, BHAFLAU_THICKETS_SCENE),
                (NASHMAU, NASHMAU_SCENE),
                (CAEDARVA_MIRE, CAEDARVA_MIRE_SCENE),
                (AYDEEWA_SUBTERRANE, AYDEEWA_SUBTERRANE_SCENE),
                (ALZADAAL_UNDERSEA_RUINS, ALZADAAL_UNDERSEA_RUINS_SCENE),
                (ARRAPAGO_REEF, ARRAPAGO_REEF_SCENE),
                (MOUNT_ZHAYOLM, MOUNT_ZHAYOLM_SCENE),
                (NAVUKGO_EXECUTION_CHAMBER, NAVUKGO_EXECUTION_CHAMBER_SCENE),
                (JADE_SEPULCHER, JADE_SEPULCHER_SCENE),
                (PERIQIA, PERIQIA_SCENE),
                (TALACCA_COVE, TALACCA_COVE_SCENE),
                (NYZUL_ISLE, NYZUL_ISLE_SCENE)
            ],
            expected.map(|(area, scene, _)| (area, scene))
        );
        assert_eq!(
            VERIFIED.len(),
            PROMATHIA_END
                + 15
                + NATION_MISSION_AREAS
                + WINGS_AREAS
                + ABYSSEA_AREAS
                + CRYSTAL_WAR_AREAS
                + ABYSSEA_MORE_AREAS
                + WINGS_MISSION_AREAS
                + ADOULIN_AREAS
                + GATE_AREAS
                + LIBRARY_AREAS
                + GLACIER_AREAS
                + SEEKERS_AREAS
                + ZVAHL_AREAS
                + FRONTIER_AREAS
                + GATE_STORY_AREAS
                + DUNGEON_AREAS
                + CLOISTER_AREAS
                + PLAIN_AREAS
                + DYNAMIS_AREAS
                + LIMBUS_AREAS
                + SUMMIT_AREAS
                + LEVEL_99_AREAS
                + ASSAULT_AREAS
        );
        // The Ashu Talif (60, `ROM4/0/13.DAT`) does not parse and is not
        // registered (28E).
        assert!(VERIFIED
            .iter()
            .all(|d| d.area != 60 && d.source != "ROM4/0/13.DAT"));
        // Wajaom and Bhaflau resolve to later patch files; the original
        // ROM4/0/4 and ROM4/0/5 are not registered.
        assert!(VERIFIED
            .iter()
            .all(|d| d.source != "ROM4/0/4.DAT" && d.source != "ROM4/0/5.DAT"));
        // Nashmau (28D) shares Whitegate's `t_gu` tag; it is its own file and
        // scene. The Remnants (73-76, Alzadaal's `d_at` siblings) are not
        // registered.
        assert_ne!(NASHMAU_SCENE, AHT_URHGAN_WHITEGATE_SCENE);
        assert!(VERIFIED.iter().all(|d| !(73..=76).contains(&d.area)));
    }
    #[test]
    fn norg_rejects_a_foreign_landscape() {
        let mut binding = crate::area::Binding {
            scene: VERIFIED.iter().find(|d| d.area == 250).unwrap().scene,
            area_ordinal: NORG,
            entity_slot: 6720 + u32::from(NORG),
            entity_source: 1,
            area_source: 2,
        };
        let area = |b| Definition::new_with_spawn(b, vec![], glam::Vec3::ZERO).unwrap();
        assert!(validate(&area(binding)).is_err());
        binding.scene = NORG_SCENE;
        assert!(validate(&area(binding)).is_ok());
    }
    #[test]
    fn old_misidentified_landscapes_are_rejected_independently_of_population_names() {
        for (ordinal, wrong) in [(102, 0xa091a9722cc49366), (103, 0xf6b251d1d185ee08)] {
            let mut binding = crate::area::Binding {
                scene: wrong,
                area_ordinal: ordinal,
                entity_slot: 6800 + u32::from(ordinal),
                entity_source: 1,
                area_source: 2,
            };
            assert!(validate(
                &Definition::new_with_spawn(binding, vec![], glam::Vec3::ZERO).unwrap()
            )
            .is_err());
            binding.scene = VERIFIED.iter().find(|d| d.area == ordinal).unwrap().scene;
            assert!(validate(
                &Definition::new_with_spawn(binding, vec![], glam::Vec3::ZERO).unwrap()
            )
            .is_ok());
        }
    }
}
