# typed: strict
# frozen_string_literal: true

# A compiler for native editable PowerPoint presentations.
class Presentlib < Formula
  desc "HTML + CSS + JS compiler for native editable PowerPoint (.pptx) slides"
  homepage "https://github.com/siddharthgolecha/presentlib"
  version "0.11.0"
  license "Apache-2.0"

  on_macos do
    if Hardware::CPU.arm?
      url "https://github.com/siddharthgolecha/presentlib/releases/download/v#{version}/presentlib-aarch64-apple-darwin.tar.gz"
      sha256 "feabc081af92f2b414044044d7ae5e47ca68cc7f8281007203649d7ec1bd5ad5"
    else
      url "https://github.com/siddharthgolecha/presentlib/releases/download/v#{version}/presentlib-x86_64-apple-darwin.tar.gz"
      sha256 "072ef23b08f5b27618e68e6bfc47f233580100641f86c35aff8108e77c5ae5ef"
    end
  end

  def install
    bin.install "presentlib"
  end

  test do
    assert_match version.to_s, shell_output("#{bin}/presentlib --version")
  end
end
