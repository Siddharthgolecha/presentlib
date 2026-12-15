type PresentLibJSON = null | boolean | number | string | PresentLibJSON[] | { [key: string]: PresentLibJSON };

declare const presentlib: Readonly<{
  call(name: string, args?: PresentLibJSON): PresentLibJSON;
  data(name: string, args?: PresentLibJSON): PresentLibJSON;
}>;
