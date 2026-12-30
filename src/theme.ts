import type { GlobalThemeOverrides } from 'naive-ui';

const fontFamily = '-apple-system, BlinkMacSystemFont, "SF Pro Text", "PingFang SC", "Segoe UI", "Microsoft YaHei", sans-serif';
const fontFamilyMono = '"SFMono-Regular", Consolas, "Liberation Mono", Menlo, monospace';

const shared = {
  fontFamily,
  fontFamilyMono,
  borderRadius: '10px',
  borderRadiusSmall: '8px',
};

export const lightThemeOverrides: GlobalThemeOverrides = {
  common: {
    ...shared,
    primaryColor: '#267f9f',
    primaryColorHover: '#216f8e',
    primaryColorPressed: '#1b5e79',
    primaryColorSuppl: '#2d8fb5',
    bodyColor: '#f4f9fb',
    cardColor: '#ffffff',
    modalColor: '#ffffff',
    popoverColor: '#ffffff',
    textColor1: '#1d3d4c',
    textColor2: '#395968',
    textColor3: '#5f7681',
    placeholderColor: '#637b86',
    dividerColor: '#e3eef3',
  },
  Button: { fontWeight: '600' },
  Card: { borderRadius: '20px', titleFontWeight: '700' },
  Input: { borderRadius: '10px' },
};

export const darkThemeOverrides: GlobalThemeOverrides = {
  common: {
    ...shared,
    primaryColor: '#55b4d4',
    primaryColorHover: '#72c4df',
    primaryColorPressed: '#3a9bbb',
    primaryColorSuppl: '#63bddb',
    bodyColor: '#0d1a20',
    cardColor: '#14252e',
    modalColor: '#14252e',
    popoverColor: '#1a2d37',
    textColor1: '#e7f3f8',
    textColor2: '#bfd4dd',
    textColor3: '#7f96a0',
    placeholderColor: '#8097a1',
    dividerColor: '#29414c',
  },
  Button: {
    fontWeight: '600',
    textColorPrimary: '#06212c',
    textColorHoverPrimary: '#06212c',
    textColorPressedPrimary: '#06212c',
    textColorFocusPrimary: '#06212c',
    textColorTextPrimary: '#8fd4e9',
    textColorTextHoverPrimary: '#b6e5f4',
    textColorTextPressedPrimary: '#72c4df',
    textColorTextFocusPrimary: '#8fd4e9',
  },
  Checkbox: {
    checkMarkColor: '#06212c',
    checkMarkColorDisabled: '#6b838d',
    checkMarkColorDisabledChecked: '#6b838d',
  },
  Card: { borderRadius: '20px', titleFontWeight: '700' },
  Input: { borderRadius: '10px' },
};
