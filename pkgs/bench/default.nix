{
  lib,
  llama-cpp,
  makeWrapper,
  rustPlatform,
}:
rustPlatform.buildRustPackage {
  pname = "bench";
  version = "0.1.0";
  src = lib.fileset.toSource {
    root = ./.;
    fileset = lib.fileset.unions [./Cargo.toml ./Cargo.lock ./src];
  };
  cargoLock.lockFile = ./Cargo.lock;

  # bench runs llama-bench and llama-fit-params
  nativeBuildInputs = [makeWrapper];
  postInstall = "wrapProgram $out/bin/bench --prefix PATH : ${llama-cpp}/bin";
}
