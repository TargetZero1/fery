cask "fery" do
  version "0.8.0"

  on_arm do
    sha256 "REPLACE_WITH_MACOS_RELEASE_SHA256"
    url "https://github.com/TargetZero1/fery/releases/download/v#{version}/Fery_#{version}_aarch64-apple-darwin.dmg"
  end

  on_intel do
    sha256 "REPLACE_WITH_MACOS_RELEASE_SHA256"
    url "https://github.com/TargetZero1/fery/releases/download/v#{version}/Fery_#{version}_x86_64-apple-darwin.dmg"
  end

  name "Fery"
  desc "Pure-Rust SFTP, S3, Cloudflare R2, MinIO and WebDAV dual-pane transfer studio"
  homepage "https://github.com/TargetZero1/fery"

  app "Fery.app"
  binary "#{appdir}/Fery.app/Contents/MacOS/fery"
end
