extension EngineID {
  var files: [Asset] {
    switch self {
    case .whisperTurbo:
      return [
        Asset(
          name: "ggml-large-v3-turbo-q5_0.bin", bytes: 574_041_195,
          hash: "394221709cd5ad1f40c46e6031ca61bce88931e6e088c188294c6d5a55ffa7e2",
          url:
            "https://huggingface.co/ggerganov/whisper.cpp/resolve/5359861c739e955e79d9a303bcbc70fb988958b1/ggml-large-v3-turbo-q5_0.bin"
        )
      ]
    case .whisperLarge:
      return [
        Asset(
          name: "ggml-large-v3-q5_0.bin", bytes: 1_081_140_203,
          hash: "d75795ecff3f83b5faa89d1900604ad8c780abd5739fae406de19f23ecd98ad1",
          url:
            "https://huggingface.co/ggerganov/whisper.cpp/resolve/5359861c739e955e79d9a303bcbc70fb988958b1/ggml-large-v3-q5_0.bin"
        )
      ]
    case .whisperSmall:
      return [
        Asset(
          name: "ggml-small.bin", bytes: 487_601_967,
          hash: "1be3a9b2063867b937e64e2ec7483364a79917e157fa98c5d94b5c1fffea987b",
          url:
            "https://huggingface.co/ggerganov/whisper.cpp/resolve/5359861c739e955e79d9a303bcbc70fb988958b1/ggml-small.bin"
        )
      ]
    case .whisperBase:
      return [
        Asset(
          name: "ggml-base.bin", bytes: 147_951_465,
          hash: "60ed5bc3dd14eea856493d334349b405782ddcaf0028d4b5df4088345fba2efe",
          url:
            "https://huggingface.co/ggerganov/whisper.cpp/resolve/5359861c739e955e79d9a303bcbc70fb988958b1/ggml-base.bin"
        )
      ]
    case .parakeetV3:
      return [
        Asset(
          name: "Decoder.mlmodelc/analytics/coremldata.bin", bytes: 243,
          hash: "4238c4e81ecd0dc94bd7dfbb60f7e2cc824107c1ffe0387b8607b72833dba350",
          url:
            "https://huggingface.co/FluidInference/parakeet-tdt-0.6b-v3-coreml/resolve/7dd20fe6b1797d35f5e3307e8b1732d9a178edfe/Decoder.mlmodelc/analytics/coremldata.bin"
        ),
        Asset(
          name: "Decoder.mlmodelc/coremldata.bin", bytes: 554,
          hash: "18647af085d87bd8f3121c8a9b4d4564c1ede038dab63d295b4e745cf2d7fb99",
          url:
            "https://huggingface.co/FluidInference/parakeet-tdt-0.6b-v3-coreml/resolve/7dd20fe6b1797d35f5e3307e8b1732d9a178edfe/Decoder.mlmodelc/coremldata.bin"
        ),
        Asset(
          name: "Decoder.mlmodelc/metadata.json", bytes: 3427,
          hash: "a39e93cd8371b8ded92635c7804fcd0590f0d1dd9415c6d19a0484be073077d9",
          url:
            "https://huggingface.co/FluidInference/parakeet-tdt-0.6b-v3-coreml/resolve/7dd20fe6b1797d35f5e3307e8b1732d9a178edfe/Decoder.mlmodelc/metadata.json"
        ),
        Asset(
          name: "Decoder.mlmodelc/model.mil", bytes: 13110,
          hash: "ef2a0a281695398a62fde86ac269c68f73d5b578d7ed3b31f2ba91a2d1ea1f35",
          url:
            "https://huggingface.co/FluidInference/parakeet-tdt-0.6b-v3-coreml/resolve/7dd20fe6b1797d35f5e3307e8b1732d9a178edfe/Decoder.mlmodelc/model.mil"
        ),
        Asset(
          name: "Decoder.mlmodelc/weights/weight.bin", bytes: 23_604_992,
          hash: "48adf0f0d47c406c8253d4f7fef967436a39da14f5a65e66d5a4b407be355d41",
          url:
            "https://huggingface.co/FluidInference/parakeet-tdt-0.6b-v3-coreml/resolve/7dd20fe6b1797d35f5e3307e8b1732d9a178edfe/Decoder.mlmodelc/weights/weight.bin"
        ),
        Asset(
          name: "Encoder.mlmodelc/analytics/coremldata.bin", bytes: 243,
          hash: "42e638870d73f26b332918a3496ce36793fbb413a81cbd3d16ba01328637a105",
          url:
            "https://huggingface.co/FluidInference/parakeet-tdt-0.6b-v3-coreml/resolve/7dd20fe6b1797d35f5e3307e8b1732d9a178edfe/Encoder.mlmodelc/analytics/coremldata.bin"
        ),
        Asset(
          name: "Encoder.mlmodelc/coremldata.bin", bytes: 485,
          hash: "d48034a167a82e88fc3df64f60af963ab3983538271175b8319e7d5720a0fb86",
          url:
            "https://huggingface.co/FluidInference/parakeet-tdt-0.6b-v3-coreml/resolve/7dd20fe6b1797d35f5e3307e8b1732d9a178edfe/Encoder.mlmodelc/coremldata.bin"
        ),
        Asset(
          name: "Encoder.mlmodelc/metadata.json", bytes: 2921,
          hash: "da24da9cca943fb29d7fa8e376d57fca7cb3aa08ca51b956b0b0e56813f087e9",
          url:
            "https://huggingface.co/FluidInference/parakeet-tdt-0.6b-v3-coreml/resolve/7dd20fe6b1797d35f5e3307e8b1732d9a178edfe/Encoder.mlmodelc/metadata.json"
        ),
        Asset(
          name: "Encoder.mlmodelc/model.mil", bytes: 959769,
          hash: "ed7b19156ca29fa7dfd6891deb9fda4b0e8893f68597c985d135736546a43808",
          url:
            "https://huggingface.co/FluidInference/parakeet-tdt-0.6b-v3-coreml/resolve/7dd20fe6b1797d35f5e3307e8b1732d9a178edfe/Encoder.mlmodelc/model.mil"
        ),
        Asset(
          name: "Encoder.mlmodelc/weights/weight.bin", bytes: 445_187_200,
          hash: "e2020f323703477a5b21d7c2d282c403e371afb5962e79877e3033e73ba6f421",
          url:
            "https://huggingface.co/FluidInference/parakeet-tdt-0.6b-v3-coreml/resolve/7dd20fe6b1797d35f5e3307e8b1732d9a178edfe/Encoder.mlmodelc/weights/weight.bin"
        ),
        Asset(
          name: "JointDecisionv3.mlmodelc/analytics/coremldata.bin", bytes: 243,
          hash: "26def4bf73dd56d29dee21c8ef97cb8969e62f6120ed1adc91e46828e2737b6c",
          url:
            "https://huggingface.co/FluidInference/parakeet-tdt-0.6b-v3-coreml/resolve/7dd20fe6b1797d35f5e3307e8b1732d9a178edfe/JointDecisionv3.mlmodelc/analytics/coremldata.bin"
        ),
        Asset(
          name: "JointDecisionv3.mlmodelc/coremldata.bin", bytes: 521,
          hash: "f5fc08b741400f0088492c9e839418b1e18522f19cba28d361dd030c5f398342",
          url:
            "https://huggingface.co/FluidInference/parakeet-tdt-0.6b-v3-coreml/resolve/7dd20fe6b1797d35f5e3307e8b1732d9a178edfe/JointDecisionv3.mlmodelc/coremldata.bin"
        ),
        Asset(
          name: "JointDecisionv3.mlmodelc/metadata.json", bytes: 3453,
          hash: "d9307211b9a37e0f0ac260c7660b1571a3de25841035cfdf9b58fd40425f890f",
          url:
            "https://huggingface.co/FluidInference/parakeet-tdt-0.6b-v3-coreml/resolve/7dd20fe6b1797d35f5e3307e8b1732d9a178edfe/JointDecisionv3.mlmodelc/metadata.json"
        ),
        Asset(
          name: "JointDecisionv3.mlmodelc/model.mil", bytes: 11775,
          hash: "be60732943389a047175111a83f8839f3eb39d4803adafa828a0871b2f39818d",
          url:
            "https://huggingface.co/FluidInference/parakeet-tdt-0.6b-v3-coreml/resolve/7dd20fe6b1797d35f5e3307e8b1732d9a178edfe/JointDecisionv3.mlmodelc/model.mil"
        ),
        Asset(
          name: "JointDecisionv3.mlmodelc/weights/weight.bin", bytes: 12_642_764,
          hash: "4e0e63d840032f7f07ddb1d64446051166281e5491bf22da8a945c41f6eedb3e",
          url:
            "https://huggingface.co/FluidInference/parakeet-tdt-0.6b-v3-coreml/resolve/7dd20fe6b1797d35f5e3307e8b1732d9a178edfe/JointDecisionv3.mlmodelc/weights/weight.bin"
        ),
        Asset(
          name: "Preprocessor.mlmodelc/analytics/coremldata.bin", bytes: 243,
          hash: "c9beeb989c8d66f8be11df59bc6df277ec76cee404f6865b46243835ef562f6d",
          url:
            "https://huggingface.co/FluidInference/parakeet-tdt-0.6b-v3-coreml/resolve/7dd20fe6b1797d35f5e3307e8b1732d9a178edfe/Preprocessor.mlmodelc/analytics/coremldata.bin"
        ),
        Asset(
          name: "Preprocessor.mlmodelc/coremldata.bin", bytes: 486,
          hash: "dbde3f2300842c1fd51ef3ff948a0bcffe65ffd2dca10707f2509f32c1d65b1d",
          url:
            "https://huggingface.co/FluidInference/parakeet-tdt-0.6b-v3-coreml/resolve/7dd20fe6b1797d35f5e3307e8b1732d9a178edfe/Preprocessor.mlmodelc/coremldata.bin"
        ),
        Asset(
          name: "Preprocessor.mlmodelc/metadata.json", bytes: 2841,
          hash: "2a98699e22d279dd37fa1d238aeb1c6db1df0d6fad687775324157689d8f3acf",
          url:
            "https://huggingface.co/FluidInference/parakeet-tdt-0.6b-v3-coreml/resolve/7dd20fe6b1797d35f5e3307e8b1732d9a178edfe/Preprocessor.mlmodelc/metadata.json"
        ),
        Asset(
          name: "Preprocessor.mlmodelc/model.mil", bytes: 28181,
          hash: "4b8518a956450fec57f06c2a21bdffc26973f7f1fa6842fb38fe917f896b6b93",
          url:
            "https://huggingface.co/FluidInference/parakeet-tdt-0.6b-v3-coreml/resolve/7dd20fe6b1797d35f5e3307e8b1732d9a178edfe/Preprocessor.mlmodelc/model.mil"
        ),
        Asset(
          name: "Preprocessor.mlmodelc/weights/weight.bin", bytes: 491072,
          hash: "129b76e3aeafa8afa3ea76d995b964b145fe83700d579f6ff42c4c38fa0968ea",
          url:
            "https://huggingface.co/FluidInference/parakeet-tdt-0.6b-v3-coreml/resolve/7dd20fe6b1797d35f5e3307e8b1732d9a178edfe/Preprocessor.mlmodelc/weights/weight.bin"
        ),
        Asset(
          name: "parakeet_vocab.json", bytes: 151122,
          hash: "7ec60e05f1b24480736ec0eed40900f4626bce1fa9a60fd700ec7e2a59198735",
          url:
            "https://huggingface.co/FluidInference/parakeet-tdt-0.6b-v3-coreml/resolve/7dd20fe6b1797d35f5e3307e8b1732d9a178edfe/parakeet_vocab.json"
        ),
      ]
    default: return []
    }
  }
}
