{
  description = "AlohaHenry's Asahi-NixOS & macOS configuration";

  nixConfig = {
    extra-substituters = [
      "https://mirrors.tuna.tsinghua.edu.cn/nix-channels/store?priority=30"
      "https://cache.numtide.com"
    ];
    extra-trusted-public-keys = [
      "niks3.numtide.com-1:DTx8wZduET09hRmMtKdQDxNNthLQETkc/yaX7M4qK0g="
    ];
  };

  inputs = {
    nixpkgs.url = "github:nixos/nixpkgs?ref=nixos-unstable";
    # Update these pins deliberately; see hosts/asahi/kernel.nix.
    nixpkgs-kernel.url = "github:nixos/nixpkgs/23bf3288d87fd6d46b0f2ef6e7050b770839f5d6";
    home-manager = {
      url = "github:nix-community/home-manager/master";
      inputs.nixpkgs.follows = "nixpkgs";
    };
    nixos-apple-silicon = {
      url = "github:nix-community/nixos-apple-silicon/8b7294c0160810bd70cc1e49f025a51ea133fe24";
      inputs.nixpkgs.follows = "nixpkgs-kernel";
    };
    nix-darwin = {
      url = "github:nix-darwin/nix-darwin/master";
      inputs.nixpkgs.follows = "nixpkgs";
    };
    plasma-manager = {
      url = "github:nix-community/plasma-manager";
      inputs.nixpkgs.follows = "nixpkgs";
      inputs.home-manager.follows = "home-manager";
    };
    sops-nix = {
      url = "github:Mic92/sops-nix";
      inputs.nixpkgs.follows = "nixpkgs";
    };
    kde-everforest = {
      url = "github:Serge2702/KDE-Everforest";
      flake = false;
    };
    nirinit = {
      url = "github:amaanq/nirinit";
      inputs.nixpkgs.follows = "nixpkgs";
    };
    reminder = {
      url = "github:AlohaHenrySCD/reminder";
      inputs.nixpkgs.follows = "nixpkgs";
    };
    llm-agents.url = "github:numtide/llm-agents.nix";
    # frpc.url = "https://nya.globalslb.net/natfrp/client/frpc/0.51.0-sakura-14/frpc_linux_arm64";
  };

  outputs =
    inputs@{
      self,
      nixpkgs,
      home-manager,
      nix-darwin,
      plasma-manager,
      # frpc,
      ...
    }:
    let
      constants = import ./constants.nix;
      mkHomeMinimal =
        system:
        let
          pkgs = import nixpkgs {
            inherit system;
            config.allowUnfree = true;
          };
        in
        home-manager.lib.homeManagerConfiguration {
          inherit pkgs;
          extraSpecialArgs = {
            inherit inputs constants;
            theme = import ./theme.nix { inherit pkgs; };
          };
          modules = [ ./home/standalone/minimal.nix ];
        };
      mkHomeLinux =
        system:
        let
          pkgs = import nixpkgs {
            inherit system;
            overlays = [ self.overlays.default ];
            config.allowUnfree = true;
          };
        in
        home-manager.lib.homeManagerConfiguration {
          inherit pkgs;
          extraSpecialArgs = {
            inherit inputs constants;
            theme = import ./theme.nix { inherit pkgs; };
          };
          modules = [
            inputs.sops-nix.homeManagerModules.sops
            ./home/standalone/linux.nix
          ];
        };
      sharedTheme =
        { pkgs, ... }:
        let
          theme = import ./theme.nix { inherit pkgs; };
        in
        {
          nixpkgs.overlays = [ self.overlays.default ];
          _module.args.theme = theme;
          home-manager.extraSpecialArgs.theme = theme;
        };
      mkNixos =
        {
          system,
          hostModules,
          hostHomeModules ? [ ],
        }:
        nixpkgs.lib.nixosSystem {
          inherit system;

          specialArgs = {
            inherit inputs constants;
          };

          modules = [
            hostModules
            sharedTheme
            home-manager.nixosModules.default
            {
              home-manager = {
                useGlobalPkgs = true;
                useUserPackages = true;

                sharedModules = [
                  plasma-manager.homeModules.plasma-manager
                  inputs.sops-nix.homeManagerModules.sops
                ];

                extraSpecialArgs = {
                  inherit inputs constants;
                };
                users.${constants.username}.imports = [
                  ./home/home.nix
                  ./home/linux.nix
                ]
                ++ hostHomeModules;
              };
            }
          ];
        };
    in
    {
      overlays.default = import ./packages/overlay.nix;

      homeConfigurations = {
        linux-x86_64-linux = mkHomeLinux "x86_64-linux";
        linux-aarch64-linux = mkHomeLinux "aarch64-linux";
        minimal-aarch64-linux = mkHomeMinimal "aarch64-linux";
        minimal-x86_64-linux = mkHomeMinimal "x86_64-linux";
        minimal-aarch64-darwin = mkHomeMinimal "aarch64-darwin";
      };

      packages = nixpkgs.lib.genAttrs [ "aarch64-linux" "x86_64-linux" "aarch64-darwin" ] (
        system:
        let
          pkgs = import nixpkgs {
            inherit system;
            config.allowUnfreePredicate = pkg: nixpkgs.lib.getName pkg == "jetbrains-sans";
          };
        in
        self.overlays.default (pkgs.extend self.overlays.default) pkgs
      );

      nixosConfigurations = {
        asahi = mkNixos {
          system = "aarch64-linux";
          hostModules = ./hosts/asahi;
          hostHomeModules = [ ./hosts/asahi/home.nix ];
        };

        asahi-debug = mkNixos {
          system = "aarch64-linux";
          hostModules = ./hosts/asahi-debug;
          hostHomeModules = [ ./hosts/asahi/home.nix ];
        };

        x86_64 = mkNixos {
          system = "x86_64-linux";
          hostModules = ./hosts/x86_64;
        };
      };

      # macbook here is host name NEED MODIFY
      darwinConfigurations.macbook = nix-darwin.lib.darwinSystem {
        specialArgs = {
          inherit inputs constants;
        };
        modules = [
          sharedTheme
          ./modules/darwin.nix
          home-manager.darwinModules.home-manager
          {
            home-manager = {
              useGlobalPkgs = true;
              useUserPackages = true;
              sharedModules = [
                inputs.sops-nix.homeManagerModules.sops
              ];
              extraSpecialArgs = {
                inherit inputs constants;
              };
              users.${constants.username} = {
                imports = [
                  ./home/home.nix
                  ./home/darwin.nix
                ];
              };
            };
          }
        ];
      };

      formatter.aarch64-linux = nixpkgs.legacyPackages.aarch64-linux.nixfmt-rfc-style;
      formatter.x86_64-linux = nixpkgs.legacyPackages.x86_64-linux.nixfmt-rfc-style;
      formatter.aarch64-darwin = nixpkgs.legacyPackages.aarch64-darwin.nixfmt-rfc-style;
    };
}
