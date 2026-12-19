class Japu < Formula
  desc "Verify local web interfaces in an isolated browser and report issues"
  homepage "https://github.com/lucaswilliameufrasio/japu"
  url "https://github.com/lucaswilliameufrasio/japu/archive/refs/tags/v0.2.0.tar.gz"
  sha256 "894141a75fd773cd3b43615f719eba61aaa1604450bffca3a365afda3aeb243b"
  license "MIT"
  head "https://github.com/lucaswilliameufrasio/japu.git", branch: "main"

  depends_on "rust" => :build
  depends_on :linux

  resource "agent-browser" do
    if Hardware::CPU.arm?
      url "https://registry.npmjs.org/@agent-browser/cli-linux-arm64-gnu/-/cli-linux-arm64-gnu-0.45.1.tgz"
      sha256 "1d3443581d2c1e6d8e25841235c8c32c22e4a6beb14be83df0400f4148e100a0"
    else
      url "https://registry.npmjs.org/@agent-browser/cli-linux-x64-gnu/-/cli-linux-x64-gnu-0.45.1.tgz"
      sha256 "1ef2edd9df1c5522ccc9b2d68ce3469e17815205025ca41929aee6291a74f7a6"
    end
  end

  resource "axe-core" do
    url "https://registry.npmjs.org/axe-core/-/axe-core-4.14.1.tgz"
    sha256 "e6b0ce02b84d892e2e33e403485e7f3d6c29e2be6df65daf44d89ba564139745"
  end

  def install
    system "cargo", "install", "--locked", "--path", ".", "--root", libexec

    package = Hardware::CPU.arm? ? "cli-linux-arm64-gnu" : "cli-linux-x64-gnu"
    runtime_node_modules = libexec/"runtime/node_modules"

    resource("agent-browser").stage do
      destination = runtime_node_modules/"@agent-browser"/package/"bin"
      destination.mkpath
      destination.install "bin/agent-browser"
    end
    chmod 0755, runtime_node_modules/"@agent-browser"/package/"bin/agent-browser"

    resource("axe-core").stage do
      destination = runtime_node_modules/"axe-core"
      destination.mkpath
      destination.install "axe.min.js"
    end

    bin.install_symlink libexec/"bin/japu"
  end

  test do
    assert_match "doctor", shell_output("#{bin}/japu --help")

    package = Hardware::CPU.arm? ? "cli-linux-arm64-gnu" : "cli-linux-x64-gnu"
    agent = libexec/"runtime/node_modules/@agent-browser"/package/"bin/agent-browser"
    assert_predicate agent, :executable?
    assert_equal "agent-browser 0.45.1", shell_output("#{agent} --version").strip

    axe = libexec/"runtime/node_modules/axe-core/axe.min.js"
    assert_predicate axe, :file?
    assert_equal "29348999450cdf2849a8e70b7912fc2da85a849da39c0d0d5394f51d4a9ed95c",
                 shell_output("sha256sum #{axe}").split.first
  end
end
