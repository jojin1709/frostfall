cask "frostfall" do
  version "1.1.0"
  sha256 :no_check

  arch arm: "arm64", intel: "x86_64"

  url "https://github.com/jojin1709/frostfall/releases/download/v#{version}/Frostfall-macos-#{arch}.dmg"
  name "Frostfall"
  desc "Lightweight pure-Rust seasonal desktop overlay"
  homepage "https://jojin1709.github.io/frostfall/"

  app "Frostfall.app"

  caveats <<~EOS
    Frostfall builds are currently unsigned. On first launch, right-click
    Frostfall.app in Applications and choose Open.
  EOS
end
