# Changelog

## [0.4.0](https://github.com/open-feature/rust-sdk/compare/open-feature-v0.3.0...open-feature-v0.4.0) (2027-01-01)


### ⚠ BREAKING CHANGES

* render EvaluationErrorCode::General as GENERAL ([#212](https://github.com/open-feature/rust-sdk/issues/212))
* implement HookData  ([#140](https://github.com/open-feature/rust-sdk/issues/140))

### 🐛 Bug Fixes

* keep evaluations working after OpenFeature::shutdown ([#217](https://github.com/open-feature/rust-sdk/issues/217)) ([6efcf33](https://github.com/open-feature/rust-sdk/commit/6efcf33cf365ba5dc91a80280b0b5b733c495770))
* log evaluation error codes separately from messages ([#220](https://github.com/open-feature/rust-sdk/issues/220)) ([1e7ab8d](https://github.com/open-feature/rust-sdk/commit/1e7ab8d6d22eda7356d2de6a0ae16f925c06534e))
* render EvaluationErrorCode::General as GENERAL ([#212](https://github.com/open-feature/rust-sdk/issues/212)) ([f77ee15](https://github.com/open-feature/rust-sdk/commit/f77ee15624664132961c1cbc2b20f61959e1bad6))


### ✨ New Features

* implement HookData  ([#140](https://github.com/open-feature/rust-sdk/issues/140)) ([01b7de5](https://github.com/open-feature/rust-sdk/commit/01b7de56e53c973af9328c971b7dd7db03135d5f))
* let applications build and read HookHints ([#213](https://github.com/open-feature/rust-sdk/issues/213)) ([e3bc7ee](https://github.com/open-feature/rust-sdk/commit/e3bc7eef3222146ac0477aaa45fe8b524c02e0f6))
* tracking support ([#184](https://github.com/open-feature/rust-sdk/issues/184)) ([2d2d90a](https://github.com/open-feature/rust-sdk/commit/2d2d90a4cefa4376101e3af7c37ef5d6f442470b))


### 🧹 Chore

* **deps:** update actions-rust-lang/setup-rust-toolchain action to v2 ([#142](https://github.com/open-feature/rust-sdk/issues/142)) ([9dacd98](https://github.com/open-feature/rust-sdk/commit/9dacd98cd473234b69ba3c5f79a895aeb4307298))
* **deps:** update actions-rust-lang/setup-rust-toolchain action to v2.0.1 ([#174](https://github.com/open-feature/rust-sdk/issues/174)) ([4a1e0d6](https://github.com/open-feature/rust-sdk/commit/4a1e0d6a86de3ba0b72a96e9b4eb0a2a8cf3b195))
* **deps:** update actions-rust-lang/setup-rust-toolchain action to v2.0.2 ([#221](https://github.com/open-feature/rust-sdk/issues/221)) ([46d009a](https://github.com/open-feature/rust-sdk/commit/46d009a13ef26a82a303ae47c77cd472594809fc))
* **deps:** update actions/checkout action to v7 ([#133](https://github.com/open-feature/rust-sdk/issues/133)) ([17ef17d](https://github.com/open-feature/rust-sdk/commit/17ef17d85e7b67db00dbbb1e634502c6ae6dc039))
* **deps:** update amannn/action-semantic-pull-request action to v6.1.1 ([#144](https://github.com/open-feature/rust-sdk/issues/144)) ([679d7fe](https://github.com/open-feature/rust-sdk/commit/679d7feec10395cd4cc4a27d8c94191af2011ca0))
* **deps:** update amannn/action-semantic-pull-request action to v6.1.2 ([#177](https://github.com/open-feature/rust-sdk/issues/177)) ([fc56510](https://github.com/open-feature/rust-sdk/commit/fc5651044c4daea36e02051fcbd455e19e24bfe8))
* **deps:** update amannn/action-semantic-pull-request action to v6.1.3 ([#185](https://github.com/open-feature/rust-sdk/issues/185)) ([5e09e33](https://github.com/open-feature/rust-sdk/commit/5e09e33f62f2328bae6d2469d4b03b062d31bea5))
* **deps:** update amannn/action-semantic-pull-request action to v6.1.4 ([#188](https://github.com/open-feature/rust-sdk/issues/188)) ([e2cc514](https://github.com/open-feature/rust-sdk/commit/e2cc514a386489ca4d86bc7aad6c84b65b16d990))
* **deps:** update marocchino/sticky-pull-request-comment action to v3 ([#130](https://github.com/open-feature/rust-sdk/issues/130)) ([ca0ef3f](https://github.com/open-feature/rust-sdk/commit/ca0ef3f46716466401fd9fa908f023bb7b08b9f2))
* **deps:** update rust crate darling to 0.24.0 ([#138](https://github.com/open-feature/rust-sdk/issues/138)) ([78eda39](https://github.com/open-feature/rust-sdk/commit/78eda3987771b38a3dc585b80aa9253492d15f43))
* **deps:** update rust crate mockall to 0.15.0 ([#134](https://github.com/open-feature/rust-sdk/issues/134)) ([d6af85e](https://github.com/open-feature/rust-sdk/commit/d6af85ec870d3c2ebe9a04fa7de76f99b16d1bf6))
* **deps:** update rust crate syn to v2.0.119 ([#122](https://github.com/open-feature/rust-sdk/issues/122)) ([8cb7217](https://github.com/open-feature/rust-sdk/commit/8cb72176283b65df2473fe7c7e63698e89c76910))
* **deps:** update taiki-e/install-action action to v2.87.12 ([#147](https://github.com/open-feature/rust-sdk/issues/147)) ([bce1220](https://github.com/open-feature/rust-sdk/commit/bce1220c292396ac4cbde45ad6c85894e207636c))
* **deps:** update taiki-e/install-action action to v2.87.13 ([#148](https://github.com/open-feature/rust-sdk/issues/148)) ([3275d67](https://github.com/open-feature/rust-sdk/commit/3275d67dea043ae488bb720c781a5a1206e15547))
* **deps:** update taiki-e/install-action action to v2.87.14 ([#149](https://github.com/open-feature/rust-sdk/issues/149)) ([f6247d5](https://github.com/open-feature/rust-sdk/commit/f6247d540500cade765b9f37a3d4b3adc7f0e0ef))
* **deps:** update taiki-e/install-action action to v2.87.15 ([#151](https://github.com/open-feature/rust-sdk/issues/151)) ([1ad7ac0](https://github.com/open-feature/rust-sdk/commit/1ad7ac0a3d5bd99e5e40223e7bbeb9ca1e79590e))
* **deps:** update taiki-e/install-action action to v2.87.16 ([#152](https://github.com/open-feature/rust-sdk/issues/152)) ([b3459c2](https://github.com/open-feature/rust-sdk/commit/b3459c2a4a31a93b2a743dea3ca884518ad04ab4))
* **deps:** update taiki-e/install-action action to v2.87.17 ([#154](https://github.com/open-feature/rust-sdk/issues/154)) ([f946576](https://github.com/open-feature/rust-sdk/commit/f946576d6d742fe8e30e5d7a99733b4170a7bc09))
* **deps:** update taiki-e/install-action action to v2.87.18 ([#155](https://github.com/open-feature/rust-sdk/issues/155)) ([249c844](https://github.com/open-feature/rust-sdk/commit/249c844eae92aca82bd72e5abb255a82f7f278fb))
* **deps:** update taiki-e/install-action action to v2.87.19 ([#156](https://github.com/open-feature/rust-sdk/issues/156)) ([a27b36c](https://github.com/open-feature/rust-sdk/commit/a27b36c7a81f588754769a1d17bcc8f48ae0bfbf))
* **deps:** update taiki-e/install-action action to v2.87.20 ([#157](https://github.com/open-feature/rust-sdk/issues/157)) ([d6b1ce6](https://github.com/open-feature/rust-sdk/commit/d6b1ce608e15a62ac1f7308b1dd4c23866502812))
* **deps:** update taiki-e/install-action action to v2.87.21 ([#158](https://github.com/open-feature/rust-sdk/issues/158)) ([528525c](https://github.com/open-feature/rust-sdk/commit/528525c6bd5d07085a7144422608e9d535142424))
* **deps:** update taiki-e/install-action action to v2.87.22 ([#159](https://github.com/open-feature/rust-sdk/issues/159)) ([3097c7a](https://github.com/open-feature/rust-sdk/commit/3097c7a9f1fe5f78ca0ea9ab5c5f58481ab89078))
* **deps:** update taiki-e/install-action action to v2.87.23 ([#160](https://github.com/open-feature/rust-sdk/issues/160)) ([96b3560](https://github.com/open-feature/rust-sdk/commit/96b35609ce78b8312d8291610fdeddd07c05d957))
* **deps:** update taiki-e/install-action action to v2.87.24 ([#161](https://github.com/open-feature/rust-sdk/issues/161)) ([495326e](https://github.com/open-feature/rust-sdk/commit/495326ea211909631032e062a451ba31689d32ce))
* **deps:** update taiki-e/install-action action to v2.87.25 ([#162](https://github.com/open-feature/rust-sdk/issues/162)) ([850c90f](https://github.com/open-feature/rust-sdk/commit/850c90f808c63c778f2b9fad05e7c7af7376d6d0))
* **deps:** update taiki-e/install-action action to v2.87.26 ([#163](https://github.com/open-feature/rust-sdk/issues/163)) ([10c0d38](https://github.com/open-feature/rust-sdk/commit/10c0d380e2fb05faed72f3e4e4acc13b58477e52))
* **deps:** update taiki-e/install-action action to v2.87.27 ([#164](https://github.com/open-feature/rust-sdk/issues/164)) ([b74dc7f](https://github.com/open-feature/rust-sdk/commit/b74dc7fe4aa56530e54a43a78bd82a135ff29ce9))
* **deps:** update taiki-e/install-action action to v2.87.28 ([#165](https://github.com/open-feature/rust-sdk/issues/165)) ([2bfe8c6](https://github.com/open-feature/rust-sdk/commit/2bfe8c605e06c597df72edfafdc81ecb9ab36d7a))
* **deps:** update taiki-e/install-action action to v2.87.29 ([#166](https://github.com/open-feature/rust-sdk/issues/166)) ([4ad8924](https://github.com/open-feature/rust-sdk/commit/4ad89248135c7866ee170f384cb2da574429d9f3))
* **deps:** update taiki-e/install-action action to v2.87.30 ([#167](https://github.com/open-feature/rust-sdk/issues/167)) ([a5a5cbc](https://github.com/open-feature/rust-sdk/commit/a5a5cbca5500b7a994ac05b2cba4e0d8e9e3f23a))
* **deps:** update taiki-e/install-action action to v2.87.31 ([#168](https://github.com/open-feature/rust-sdk/issues/168)) ([4ae3330](https://github.com/open-feature/rust-sdk/commit/4ae333026e3a4a0da1e9d4fe57c6611e3472f35b))
* **deps:** update taiki-e/install-action action to v2.87.32 ([#169](https://github.com/open-feature/rust-sdk/issues/169)) ([2a417c1](https://github.com/open-feature/rust-sdk/commit/2a417c1fdb1c076f2bd4025adb40ed8d7451a4c6))
* **deps:** update taiki-e/install-action action to v2.88.0 ([#170](https://github.com/open-feature/rust-sdk/issues/170)) ([5ea3552](https://github.com/open-feature/rust-sdk/commit/5ea3552d828d1355965e0d83f2948689bebb215d))
* **deps:** update taiki-e/install-action action to v2.88.1 ([#171](https://github.com/open-feature/rust-sdk/issues/171)) ([a77de64](https://github.com/open-feature/rust-sdk/commit/a77de647ebbbc4b1d3babc2ca9011b4c0875016a))
* **deps:** update taiki-e/install-action action to v2.89.0 ([#172](https://github.com/open-feature/rust-sdk/issues/172)) ([813bd93](https://github.com/open-feature/rust-sdk/commit/813bd936125a8db6bd64e0898e7fd4c728c6523a))
* **deps:** update taiki-e/install-action action to v2.89.1 ([#175](https://github.com/open-feature/rust-sdk/issues/175)) ([4b93f15](https://github.com/open-feature/rust-sdk/commit/4b93f15dc7129ceef610034d3391c22fdec398e9))
* **deps:** update taiki-e/install-action action to v2.90.1 ([#176](https://github.com/open-feature/rust-sdk/issues/176)) ([bf46c9b](https://github.com/open-feature/rust-sdk/commit/bf46c9bfabcbf68442c5810faf4101179d6f82b6))
* **deps:** update taiki-e/install-action action to v2.90.10 ([#190](https://github.com/open-feature/rust-sdk/issues/190)) ([f5b6510](https://github.com/open-feature/rust-sdk/commit/f5b6510da4dced85cce726b0ea9ff9c6ec08b55b))
* **deps:** update taiki-e/install-action action to v2.90.11 ([#191](https://github.com/open-feature/rust-sdk/issues/191)) ([3568b68](https://github.com/open-feature/rust-sdk/commit/3568b6836c474008ba78b36b54ba78bbf12abbf8))
* **deps:** update taiki-e/install-action action to v2.90.12 ([#200](https://github.com/open-feature/rust-sdk/issues/200)) ([4a527f9](https://github.com/open-feature/rust-sdk/commit/4a527f9a3d70949e42740a483f47a1e2aac02eb3))
* **deps:** update taiki-e/install-action action to v2.90.13 ([#201](https://github.com/open-feature/rust-sdk/issues/201)) ([fe121aa](https://github.com/open-feature/rust-sdk/commit/fe121aaf79d6eff784a27feb84d0b4f9671913da))
* **deps:** update taiki-e/install-action action to v2.90.14 ([#202](https://github.com/open-feature/rust-sdk/issues/202)) ([d47b880](https://github.com/open-feature/rust-sdk/commit/d47b880d123cbe148fd60c0b8f3dcd8cf2816ae8))
* **deps:** update taiki-e/install-action action to v2.90.15 ([#204](https://github.com/open-feature/rust-sdk/issues/204)) ([aec647f](https://github.com/open-feature/rust-sdk/commit/aec647ff1950a60fe29c35d1098c30694859b4eb))
* **deps:** update taiki-e/install-action action to v2.90.16 ([#205](https://github.com/open-feature/rust-sdk/issues/205)) ([ccbc8ce](https://github.com/open-feature/rust-sdk/commit/ccbc8ce0f73866a8d4f05078c6e37544079cb30d))
* **deps:** update taiki-e/install-action action to v2.90.17 ([#207](https://github.com/open-feature/rust-sdk/issues/207)) ([5c80d30](https://github.com/open-feature/rust-sdk/commit/5c80d3081d219ef248bf94e71e5bb1d070819cb8))
* **deps:** update taiki-e/install-action action to v2.90.18 ([#208](https://github.com/open-feature/rust-sdk/issues/208)) ([f986355](https://github.com/open-feature/rust-sdk/commit/f9863552f6139eb76690181f451c343aadfed445))
* **deps:** update taiki-e/install-action action to v2.90.19 ([#210](https://github.com/open-feature/rust-sdk/issues/210)) ([227f8c5](https://github.com/open-feature/rust-sdk/commit/227f8c5d1d207a177f3abf5cb235d17c2c04ed11))
* **deps:** update taiki-e/install-action action to v2.90.2 ([#179](https://github.com/open-feature/rust-sdk/issues/179)) ([bcabaec](https://github.com/open-feature/rust-sdk/commit/bcabaece30b7b8ce00958287be3f2e1f9b83b63d))
* **deps:** update taiki-e/install-action action to v2.90.3 ([#180](https://github.com/open-feature/rust-sdk/issues/180)) ([14d7a37](https://github.com/open-feature/rust-sdk/commit/14d7a374a482b56d5b5bae2d879fa0f1c843e44f))
* **deps:** update taiki-e/install-action action to v2.90.4 ([#181](https://github.com/open-feature/rust-sdk/issues/181)) ([f424070](https://github.com/open-feature/rust-sdk/commit/f4240705b4e702daa374ddfbb408b9e05a997879))
* **deps:** update taiki-e/install-action action to v2.90.5 ([#182](https://github.com/open-feature/rust-sdk/issues/182)) ([4e1a91c](https://github.com/open-feature/rust-sdk/commit/4e1a91c9dd60dfc40341f663537a3b80ee741455))
* **deps:** update taiki-e/install-action action to v2.90.6 ([#183](https://github.com/open-feature/rust-sdk/issues/183)) ([3ec5848](https://github.com/open-feature/rust-sdk/commit/3ec5848906793f3d32a6cfeaa20775f10926a829))
* **deps:** update taiki-e/install-action action to v2.90.7 ([#186](https://github.com/open-feature/rust-sdk/issues/186)) ([55a6225](https://github.com/open-feature/rust-sdk/commit/55a6225cd3a6b847a96d9dfe3d2fe6d3ce0958df))
* **deps:** update taiki-e/install-action action to v2.90.8 ([#187](https://github.com/open-feature/rust-sdk/issues/187)) ([e62092e](https://github.com/open-feature/rust-sdk/commit/e62092e8a42d8c36eae6216d6819e51f2d875607))
* **deps:** update taiki-e/install-action action to v2.90.9 ([#189](https://github.com/open-feature/rust-sdk/issues/189)) ([50c26d1](https://github.com/open-feature/rust-sdk/commit/50c26d19fd84226a58986b14b90d11ac3c16fcad))
* **deps:** update taiki-e/install-action action to v2.91.0 ([#211](https://github.com/open-feature/rust-sdk/issues/211)) ([ca9ea4a](https://github.com/open-feature/rust-sdk/commit/ca9ea4abf79a4265195f7f856ba2ddd6faaf9604))
* **deps:** update taiki-e/install-action action to v2.91.1 ([#219](https://github.com/open-feature/rust-sdk/issues/219)) ([be01dae](https://github.com/open-feature/rust-sdk/commit/be01daebe9a2743cba5a664dd618d273a720a921))
* **deps:** update taiki-e/install-action action to v2.91.10 ([#231](https://github.com/open-feature/rust-sdk/issues/231)) ([96d5720](https://github.com/open-feature/rust-sdk/commit/96d57204ab1901dd42fb28d88ec27e743f555957))
* **deps:** update taiki-e/install-action action to v2.91.11 ([#232](https://github.com/open-feature/rust-sdk/issues/232)) ([c251f4b](https://github.com/open-feature/rust-sdk/commit/c251f4bbc7951d2045be459a2356ec959317a554))
* **deps:** update taiki-e/install-action action to v2.91.12 ([#233](https://github.com/open-feature/rust-sdk/issues/233)) ([abb3067](https://github.com/open-feature/rust-sdk/commit/abb30673f799658a3a11b1a3d71b17f96a7e3817))
* **deps:** update taiki-e/install-action action to v2.91.13 ([#234](https://github.com/open-feature/rust-sdk/issues/234)) ([fb3c137](https://github.com/open-feature/rust-sdk/commit/fb3c1375afaa4bec7d6ad728e4dbcca997559c91))
* **deps:** update taiki-e/install-action action to v2.91.2 ([#222](https://github.com/open-feature/rust-sdk/issues/222)) ([d63673c](https://github.com/open-feature/rust-sdk/commit/d63673c3df8f24d123ece3838041cb5ac478c27d))
* **deps:** update taiki-e/install-action action to v2.91.3 ([#223](https://github.com/open-feature/rust-sdk/issues/223)) ([2906493](https://github.com/open-feature/rust-sdk/commit/29064939969c7cf382014487134d03f9316fe002))
* **deps:** update taiki-e/install-action action to v2.91.4 ([#225](https://github.com/open-feature/rust-sdk/issues/225)) ([e1ebafa](https://github.com/open-feature/rust-sdk/commit/e1ebafa35d290596160247d0d245e1f9a6765e0d))
* **deps:** update taiki-e/install-action action to v2.91.5 ([#226](https://github.com/open-feature/rust-sdk/issues/226)) ([be2d111](https://github.com/open-feature/rust-sdk/commit/be2d1114ff2f408c556ee773b13a25558681fb74))
* **deps:** update taiki-e/install-action action to v2.91.6 ([#227](https://github.com/open-feature/rust-sdk/issues/227)) ([63615df](https://github.com/open-feature/rust-sdk/commit/63615df61446213dcabc32395f7dfc2b309c414d))
* **deps:** update taiki-e/install-action action to v2.91.7 ([#228](https://github.com/open-feature/rust-sdk/issues/228)) ([2188713](https://github.com/open-feature/rust-sdk/commit/21887133e4d6598d98b2087e54f205e1c9197f3c))
* **deps:** update taiki-e/install-action action to v2.91.8 ([#229](https://github.com/open-feature/rust-sdk/issues/229)) ([69df7bf](https://github.com/open-feature/rust-sdk/commit/69df7bfe2137e05f1f3a2cd007ac09e14303bbc3))
* **deps:** update taiki-e/install-action action to v2.91.9 ([#230](https://github.com/open-feature/rust-sdk/issues/230)) ([07ce555](https://github.com/open-feature/rust-sdk/commit/07ce555cd9438c1ba002f9705456b78e9ee8a5e2))
* extend from org renovate config ([#143](https://github.com/open-feature/rust-sdk/issues/143)) ([397b2fe](https://github.com/open-feature/rust-sdk/commit/397b2feadd7378ec0e2ae61e78b0149079ab9bf2))
* standardize/update release please config ([#153](https://github.com/open-feature/rust-sdk/issues/153)) ([d9484d8](https://github.com/open-feature/rust-sdk/commit/d9484d8d8ee046c775c48a6dce0de2a7819a97f9))


### 📚 Documentation

* fix inaccuracies in README code examples and descriptions ([#129](https://github.com/open-feature/rust-sdk/issues/129)) ([abe65b8](https://github.com/open-feature/rust-sdk/commit/abe65b862149347b7a08385c60f738eebafd444f))

## [0.3.0](https://github.com/open-feature/rust-sdk/compare/open-feature-v0.2.7...open-feature-v0.3.0) (2026-02-24)


### ⚠ BREAKING CHANGES

* replace lazy_static with std::sync::OnceLock ([#127](https://github.com/open-feature/rust-sdk/issues/127))

### 🐛 Bug Fixes

* **deps:** update rust crate darling to 0.23.0 ([#119](https://github.com/open-feature/rust-sdk/issues/119)) ([596daa8](https://github.com/open-feature/rust-sdk/commit/596daa8c7c766d0634031800034a6d17b01c8ebc))
* **deps:** update rust crate mockall to 0.14.0 ([#118](https://github.com/open-feature/rust-sdk/issues/118)) ([aa3a6fb](https://github.com/open-feature/rust-sdk/commit/aa3a6fbae6d28718bf79de36f8650006d0024ca8))


### 🧹 Chore

* Bump min rust version ([#125](https://github.com/open-feature/rust-sdk/issues/125)) ([7f74461](https://github.com/open-feature/rust-sdk/commit/7f7446137509f499a29c87c3ba228e1c4430d7c8))
* **deps:** replace google-github-actions/release-please-action action with googleapis/release-please-action v4 ([#112](https://github.com/open-feature/rust-sdk/issues/112)) ([44d20fb](https://github.com/open-feature/rust-sdk/commit/44d20fb6de6c95f202ce541126482c450ecb6404))
* **deps:** update actions/checkout action to v6 ([#117](https://github.com/open-feature/rust-sdk/issues/117)) ([58461b8](https://github.com/open-feature/rust-sdk/commit/58461b835f51a0df25cb00177ed2c54d4cfbf29b))
* update license copyright and add .cursor to gitignore ([#115](https://github.com/open-feature/rust-sdk/issues/115)) ([7b975f1](https://github.com/open-feature/rust-sdk/commit/7b975f13c21c7d2787f0342bd21d8ce02e64121d))


### 📚 Documentation

* update rust sdk release link in README ([#121](https://github.com/open-feature/rust-sdk/issues/121)) ([4efe245](https://github.com/open-feature/rust-sdk/commit/4efe245f4cd687feca40c2632fa7cd2ff566465c))


### 🔄 Refactoring

* replace lazy_static with std::sync::OnceLock ([#127](https://github.com/open-feature/rust-sdk/issues/127)) ([8d9182a](https://github.com/open-feature/rust-sdk/commit/8d9182af10b37ecfebe0e2e80248cddad1159798))

## [0.2.7](https://github.com/open-feature/rust-sdk/compare/open-feature-v0.2.6...open-feature-v0.2.7) (2025-09-28)


### 🐛 Bug Fixes

* **deps:** update rust crate typed-builder to 0.22.0 ([#108](https://github.com/open-feature/rust-sdk/issues/108)) ([2d37078](https://github.com/open-feature/rust-sdk/commit/2d370781dcdf9c132f00a97f4faaa57e825f1db4))


### 🧹 Chore

* **deps:** update amannn/action-semantic-pull-request action to v6 ([#106](https://github.com/open-feature/rust-sdk/issues/106)) ([6792c03](https://github.com/open-feature/rust-sdk/commit/6792c039b571f457c6bd1de222f623faebef2a58))

## [0.2.6](https://github.com/open-feature/rust-sdk/compare/open-feature-v0.2.5...open-feature-v0.2.6) (2025-09-27)


### 🐛 Bug Fixes

* **deps:** update rust crate darling to 0.21.0 ([#104](https://github.com/open-feature/rust-sdk/issues/104)) ([9751eff](https://github.com/open-feature/rust-sdk/commit/9751eff032b0fe52b879403722f9c798ca598808))
* **deps:** update rust crate typed-builder to 0.21.0 ([#98](https://github.com/open-feature/rust-sdk/issues/98)) ([c9699e9](https://github.com/open-feature/rust-sdk/commit/c9699e9b64ceb165e7914ba7c2bf27b5a3ae0dee))


### 🧹 Chore

* **deps:** update actions/checkout action to v5 ([#105](https://github.com/open-feature/rust-sdk/issues/105)) ([ab535c9](https://github.com/open-feature/rust-sdk/commit/ab535c9fe01ce73cf4058c4d98320e8260bd2150))


### 📚 Documentation

* fix typo on the readme ([97edee6](https://github.com/open-feature/rust-sdk/commit/97edee669a79388fa67807d1e362e0a382e3c1a9))

## [0.2.5](https://github.com/open-feature/rust-sdk/compare/open-feature-v0.2.4...open-feature-v0.2.5) (2025-01-13)


### ✨ New Features

* Add hooks implementation ([#95](https://github.com/open-feature/rust-sdk/issues/95)) ([2fd80ae](https://github.com/open-feature/rust-sdk/commit/2fd80ae4ab0adebc0de40550192e9793f577c72d))


### 🧹 Chore

* Add configs for centrally managed spec compliance checking. ([#73](https://github.com/open-feature/rust-sdk/issues/73)) ([40431aa](https://github.com/open-feature/rust-sdk/commit/40431aa3cc6284357d2ed845ee9725ae5da80896))
* fix MSRV build ([#91](https://github.com/open-feature/rust-sdk/issues/91)) ([d82a3ec](https://github.com/open-feature/rust-sdk/commit/d82a3ec8453d639cc1f596490e19a1255590d1c1))


### 📚 Documentation

* add CONTRIBUTING.md to guide contributors ([#88](https://github.com/open-feature/rust-sdk/issues/88)) ([81d01b6](https://github.com/open-feature/rust-sdk/commit/81d01b678c14cf8043f83fa25167c06d0626e3a7))

## [0.2.4](https://github.com/open-feature/rust-sdk/compare/open-feature-v0.2.3...open-feature-v0.2.4) (2024-08-12)


### 🐛 Bug Fixes

* **deps:** update rust crate async-trait to 0.1.80 ([#76](https://github.com/open-feature/rust-sdk/issues/76)) ([1078042](https://github.com/open-feature/rust-sdk/commit/10780429edd180c73ad738b1bfb5689c7da30a62))
* **deps:** update rust crate darling to v0.20.10 ([#82](https://github.com/open-feature/rust-sdk/issues/82)) ([c35f593](https://github.com/open-feature/rust-sdk/commit/c35f593400a487481ff3acd1774d7f8f566558f8))
* **deps:** update rust crate darling to v0.20.9 ([#81](https://github.com/open-feature/rust-sdk/issues/81)) ([2c926d8](https://github.com/open-feature/rust-sdk/commit/2c926d81aac223b52969bf0833a0340c90410404))
* **deps:** update rust crate mockall to 0.12.1 ([#77](https://github.com/open-feature/rust-sdk/issues/77)) ([34facac](https://github.com/open-feature/rust-sdk/commit/34facac08728957b843bfaf360a7e12fde38da61))
* **deps:** update rust crate mockall to 0.13.0 ([#84](https://github.com/open-feature/rust-sdk/issues/84)) ([2d99576](https://github.com/open-feature/rust-sdk/commit/2d99576a671be1d676bd623f20ddc84a89ee4bfe))
* **deps:** update rust crate serde_json to 1.0.116 ([#78](https://github.com/open-feature/rust-sdk/issues/78)) ([0116d78](https://github.com/open-feature/rust-sdk/commit/0116d788fe2b8c96c0968e829bbdaf27847b0a46))
* **deps:** update rust crate time to 0.3.36 ([#79](https://github.com/open-feature/rust-sdk/issues/79)) ([1ab8087](https://github.com/open-feature/rust-sdk/commit/1ab8087f30b35706b767d2cea2780c7c20890a1a))
* **deps:** update rust crate typed-builder to 0.18.2 ([#80](https://github.com/open-feature/rust-sdk/issues/80)) ([c48e29f](https://github.com/open-feature/rust-sdk/commit/c48e29f0e6259a6da58a4d650bab246a29e6cb3d))
* **deps:** update rust crate typed-builder to 0.19.0 ([#83](https://github.com/open-feature/rust-sdk/issues/83)) ([cc26526](https://github.com/open-feature/rust-sdk/commit/cc2652691baac13392bc2203358f2213ac01f5e5))
* reexport `async_trait::async_trait` ([#74](https://github.com/open-feature/rust-sdk/issues/74)) ([40f911e](https://github.com/open-feature/rust-sdk/commit/40f911ec396086d4f05aeec6f4bba2ccdee258a8))

## [0.2.3](https://github.com/open-feature/rust-sdk/compare/open-feature-v0.2.2...open-feature-v0.2.3) (2024-04-16)


### 🐛 Bug Fixes

* **deps:** update rust crate tokio to 1.37 ([#69](https://github.com/open-feature/rust-sdk/issues/69)) ([b6b418b](https://github.com/open-feature/rust-sdk/commit/b6b418b70ff655dcc31b30a5d7966e09f46038b2))
* specfinder was using an incorrect regex ([#72](https://github.com/open-feature/rust-sdk/issues/72)) ([cd42b8c](https://github.com/open-feature/rust-sdk/commit/cd42b8c228f196a035e9826fa354a308bc095a68))

## [0.2.2](https://github.com/open-feature/rust-sdk/compare/open-feature-v0.2.1...open-feature-v0.2.2) (2024-03-01)


### 🐛 Bug Fixes

* **deps:** update rust crate darling to 0.20.6 ([#64](https://github.com/open-feature/rust-sdk/issues/64)) ([0397117](https://github.com/open-feature/rust-sdk/commit/039711764b8fc0c495208729117bac20fe9db69c))
* **deps:** update rust crate darling to 0.20.8 ([#67](https://github.com/open-feature/rust-sdk/issues/67)) ([e1606c3](https://github.com/open-feature/rust-sdk/commit/e1606c3eb80cfe18843142139cdf9fd4505bc851))
* **deps:** update rust crate serde_json to 1.0.114 ([#66](https://github.com/open-feature/rust-sdk/issues/66)) ([812efe3](https://github.com/open-feature/rust-sdk/commit/812efe3538948b7e9265f463a5ba8722b2e61789))


### 🧹 Chore

* change Cargo.toml file to reference minor version ([#68](https://github.com/open-feature/rust-sdk/issues/68)) ([24fff2e](https://github.com/open-feature/rust-sdk/commit/24fff2e7a75dd74192b469f1dede272fe59c3118))

## [0.2.1](https://github.com/open-feature/rust-sdk/compare/open-feature-v0.2.0...open-feature-v0.2.1) (2024-02-13)


### 🐛 Bug Fixes

* **deps:** update rust crate darling to 0.20.5 ([#61](https://github.com/open-feature/rust-sdk/issues/61)) ([921f027](https://github.com/open-feature/rust-sdk/commit/921f027b8e60cb149af153a7047c2f22417b975c))
* **deps:** update rust crate serde_json to 1.0.113 ([#60](https://github.com/open-feature/rust-sdk/issues/60)) ([04125b2](https://github.com/open-feature/rust-sdk/commit/04125b2fd556013532dd9d44c21e424ca01760f6))
* **deps:** update rust crate time to 0.3.34 ([#62](https://github.com/open-feature/rust-sdk/issues/62)) ([a8e0ddb](https://github.com/open-feature/rust-sdk/commit/a8e0ddb2d17e66301bb8e09dc2396747eb1ebb15))
* **deps:** update rust crate tokio to 1.36.0 ([#63](https://github.com/open-feature/rust-sdk/issues/63)) ([f99de1c](https://github.com/open-feature/rust-sdk/commit/f99de1cfd49cde660425f5fb2ca8f54c50e1f738))
* **deps:** update rust crate typed-builder to 0.18.1 ([#58](https://github.com/open-feature/rust-sdk/issues/58)) ([396bf02](https://github.com/open-feature/rust-sdk/commit/396bf022402b8864cf136aa458052296fdb757b4))

## [0.2.0](https://github.com/open-feature/rust-sdk/compare/open-feature-v0.1.5...open-feature-v0.2.0) (2024-01-11)


### ⚠ BREAKING CHANGES

* re-design No-op Provider ([#56](https://github.com/open-feature/rust-sdk/issues/56))

### 🐛 Bug Fixes

* **deps:** update rust crate async-trait to 0.1.77 ([#52](https://github.com/open-feature/rust-sdk/issues/52)) ([50390e8](https://github.com/open-feature/rust-sdk/commit/50390e87b8cdd44d7a509aa9174ae3f0a53342f4))
* **deps:** update rust crate serde_json to 1.0.110 ([#53](https://github.com/open-feature/rust-sdk/issues/53)) ([1d90cd9](https://github.com/open-feature/rust-sdk/commit/1d90cd9b884999285be79604c6c7b90be24d936e))
* **deps:** update rust crate serde_json to 1.0.111 ([#54](https://github.com/open-feature/rust-sdk/issues/54)) ([78b0bf3](https://github.com/open-feature/rust-sdk/commit/78b0bf3aab39d41bd0938b4b903eacfe0de6654a))


### ✨ New Features

* re-design No-op Provider ([#56](https://github.com/open-feature/rust-sdk/issues/56)) ([554cf22](https://github.com/open-feature/rust-sdk/commit/554cf22302781ee5c2015e75c514be3d4be67ca5))

## [0.1.5](https://github.com/open-feature/rust-sdk/compare/open-feature-v0.1.4...open-feature-v0.1.5) (2023-12-20)


### 🐛 Bug Fixes

* **deps:** update rust crate time to 0.3.31 ([#47](https://github.com/open-feature/rust-sdk/issues/47)) ([cb734b0](https://github.com/open-feature/rust-sdk/commit/cb734b0979bab5d205b7d313c2aff913f696bc65))
* **deps:** update rust crate tokio to 1.35.1 ([#48](https://github.com/open-feature/rust-sdk/issues/48)) ([8d5dd69](https://github.com/open-feature/rust-sdk/commit/8d5dd6915a6c36e5ff86e66cd33cefe7450f2d5a))


### ✨ New Features

* add conversion from &serde_json::Value ([#46](https://github.com/open-feature/rust-sdk/issues/46)) ([d450bad](https://github.com/open-feature/rust-sdk/commit/d450bad6993b9fc5e8365da38df64d2321a74281))

## [0.1.4](https://github.com/open-feature/rust-sdk/compare/open-feature-v0.1.3...open-feature-v0.1.4) (2023-12-19)


### ✨ New Features

* add (optional) serde_json conversion support ([#45](https://github.com/open-feature/rust-sdk/issues/45)) ([6dde097](https://github.com/open-feature/rust-sdk/commit/6dde097b160ce821ac2f662e5eb1c3b8855559c0))

## [0.1.3](https://github.com/open-feature/rust-sdk/compare/open-feature-v0.1.2...open-feature-v0.1.3) (2023-12-15)


### 🐛 Bug Fixes

* **deps:** update rust crate async-trait to 0.1.74 ([#37](https://github.com/open-feature/rust-sdk/issues/37)) ([d5e9d91](https://github.com/open-feature/rust-sdk/commit/d5e9d91a100009dfc8bd9e1459b404c8ee0f4f30))
* **deps:** update rust crate time to 0.3.30 ([#36](https://github.com/open-feature/rust-sdk/issues/36)) ([864ba1f](https://github.com/open-feature/rust-sdk/commit/864ba1fb333b748b806e72c18412e79e9dbd613d))
* **deps:** update rust crate tokio to 1.33.0 ([#35](https://github.com/open-feature/rust-sdk/issues/35)) ([c3624f8](https://github.com/open-feature/rust-sdk/commit/c3624f8d534cf5b8bdbb6dcecd10d1d9ec8f0210))
* **deps:** update rust crate tokio to 1.34.0 ([#40](https://github.com/open-feature/rust-sdk/issues/40)) ([959d3ed](https://github.com/open-feature/rust-sdk/commit/959d3ed9f934af17ab02b5c35d9d26d38673a903))
* **deps:** update rust crate tokio to 1.35.0 ([#42](https://github.com/open-feature/rust-sdk/issues/42)) ([a0f9f80](https://github.com/open-feature/rust-sdk/commit/a0f9f8058e35dc84bd09a16c042c72e56f15d91d))
* **deps:** update rust crate typed-builder to 0.18.0 ([#38](https://github.com/open-feature/rust-sdk/issues/38)) ([4f6c2cb](https://github.com/open-feature/rust-sdk/commit/4f6c2cb2d45029322819f34a742a93f81a1d6031))


### ✨ New Features

* use TryFrom instead of custom trait for StructValue conversion ([#43](https://github.com/open-feature/rust-sdk/issues/43)) ([8981b45](https://github.com/open-feature/rust-sdk/commit/8981b45abef478a720a582f43a30aecd2d68a4d5))


### 🧹 Chore

* add badges to readme ([bf4b901](https://github.com/open-feature/rust-sdk/commit/bf4b901ff7a6574fd2f44287842aea39e23a204b))
* add release badge to readme ([#33](https://github.com/open-feature/rust-sdk/issues/33)) ([31b0e48](https://github.com/open-feature/rust-sdk/commit/31b0e487a2ad6376d4b994b35410556ac8cd80ae))
* **deps:** update actions/checkout action to v4 ([#28](https://github.com/open-feature/rust-sdk/issues/28)) ([1cb61c9](https://github.com/open-feature/rust-sdk/commit/1cb61c93534ae037b7dd2c143e03809b877c2728))
* **deps:** update google-github-actions/release-please-action action to v4 ([#41](https://github.com/open-feature/rust-sdk/issues/41)) ([f6c8cba](https://github.com/open-feature/rust-sdk/commit/f6c8cbacbe5106355d565858f5f43637b0e4203f))
* update readme ([397ff70](https://github.com/open-feature/rust-sdk/commit/397ff70ae1526f7741dcbe57df1fc6b8036ad90e))
* update readme for automated inclusion ([#39](https://github.com/open-feature/rust-sdk/issues/39)) ([7b52561](https://github.com/open-feature/rust-sdk/commit/7b52561c14befc304a91508fbe9d526664b2be47))

## [0.1.2](https://github.com/open-feature/rust-sdk/compare/open-feature-v0.1.1...open-feature-v0.1.2) (2023-09-27)


### 🐛 Bug Fixes

* update license to a valid license identifier ([88e38e4](https://github.com/open-feature/rust-sdk/commit/88e38e454d4ee06ff7b83b4abb025a857d48f30a))

## [0.1.1](https://github.com/open-feature/rust-sdk/compare/open-feature-v0.1.0...open-feature-v0.1.1) (2023-09-27)


### 🐛 Bug Fixes

* **deps:** update rust crate time to 0.3.29 ([#26](https://github.com/open-feature/rust-sdk/issues/26)) ([affff7e](https://github.com/open-feature/rust-sdk/commit/affff7eb912a475cd4314a609f388bb62d4cd84c))
* **deps:** update rust crate typed-builder to 0.16.1 ([#22](https://github.com/open-feature/rust-sdk/issues/22)) ([953f68b](https://github.com/open-feature/rust-sdk/commit/953f68b5b462f8662837822f160d10a998e3f607))
* **deps:** update rust crate typed-builder to 0.16.2 ([#25](https://github.com/open-feature/rust-sdk/issues/25)) ([4808212](https://github.com/open-feature/rust-sdk/commit/4808212f59471c51be1558dfd43e5c44d6bda811))


### ✨ New Features

* add shutdown() function to provider trait ([9f779b3](https://github.com/open-feature/rust-sdk/commit/9f779b32aac79970052b8a65d0d9bbf7beb1605a))
* enhance singleton and tests ([3a655bf](https://github.com/open-feature/rust-sdk/commit/3a655bfd46facaa7d975268ac36a37396f02b298))
* implement evaluation details and re-design evaluation API ([#24](https://github.com/open-feature/rust-sdk/issues/24)) ([d6aace1](https://github.com/open-feature/rust-sdk/commit/d6aace1a47ed41974a2916fd7576c59fbeeba9d2))
* implement support for array type ([#19](https://github.com/open-feature/rust-sdk/issues/19)) ([525223d](https://github.com/open-feature/rust-sdk/commit/525223d6fb88e10bdb0a05e8f6acedbdb8fa4f7e))


### 🧹 Chore

* Add tooling to detect missing specification tests ([#23](https://github.com/open-feature/rust-sdk/issues/23)) ([daf2ae2](https://github.com/open-feature/rust-sdk/commit/daf2ae2d4d742814418c39976bffb71e5a865a1a))
* adding WIP label to readme. ([734e813](https://github.com/open-feature/rust-sdk/commit/734e8131457ee3a04a358c7b16ee6dbee6074c8a))
* **deps:** update actions/checkout action to v4 ([#14](https://github.com/open-feature/rust-sdk/issues/14)) ([98d12c0](https://github.com/open-feature/rust-sdk/commit/98d12c043d47e1210d707b5fa1cafd6b50cd8aec))
* prepare for automatic release ([#27](https://github.com/open-feature/rust-sdk/issues/27)) ([4aa0dd5](https://github.com/open-feature/rust-sdk/commit/4aa0dd55d6e33b7881a560595377d659767d891e))


### 🔄 Refactoring

* change EvaluationContext to take a reference ([9cc5af2](https://github.com/open-feature/rust-sdk/commit/9cc5af29a20b96c7ce0f16779039d2e6fa677c65))
