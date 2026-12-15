# typed: strict
# frozen_string_literal: true

# A compiler for native editable PowerPoint presentations.
class Presentlib < Formula
  desc "HTML + CSS + JS compiler for native editable PowerPoint (.pptx) slides"
  homepage "https://github.com/siddharthgolecha/presentlib"
  version "0.6.0"
  license "Apache-2.0"

  on_macos do
    if Hardware::CPU.arm?
      url "https://github.com/siddharthgolecha/presentlib/releases/download/v#{version}/presentlib-aarch64-apple-darwin.tar.gz"
      sha256 "e99f2ee2538a766fe401ae59ca4fac5fa7ea97c3057905fd40c655c671d87729"
    else
      url "https://github.com/siddharthgolecha/presentlib/releases/download/v#{version}/presentlib-x86_64-apple-darwin.tar.gz"
      sha256 "90bd1743a4250ca2ffe0ee1458153543877e8d71e08be29257a6ab9c145346fb"
    end
  end

  def install
    bin.install "presentlib"
  end

  test do
    assert_match version, shell_output("#{bin}/presentlib --version")
  end
end
