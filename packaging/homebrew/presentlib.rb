# typed: strict
# frozen_string_literal: true

# A compiler for native editable PowerPoint presentations.
class Presentlib < Formula
  desc "HTML + CSS + JS compiler for native editable PowerPoint (.pptx) slides"
  homepage "https://github.com/siddharthgolecha/presentlib"
  version "0.8.0"
  license "Apache-2.0"

  on_macos do
    if Hardware::CPU.arm?
      url "https://github.com/siddharthgolecha/presentlib/releases/download/v#{version}/presentlib-aarch64-apple-darwin.tar.gz"
      sha256 "f126f1c5227c7276c788624512de804230e2741e93a68ad2768123c3d07345e9"
    else
      url "https://github.com/siddharthgolecha/presentlib/releases/download/v#{version}/presentlib-x86_64-apple-darwin.tar.gz"
      sha256 "a3145c1beb07767d79da558e23a557ca34664c2e570a587c0ba77c1cf4a08591"
    end
  end

  def install
    bin.install "presentlib"
  end

  test do
    assert_match version, shell_output("#{bin}/presentlib --version")
  end
end
