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
    primaryColor: '#3c82f6',
    primaryColorHover: '#2563d6',
    primaryColorPressed: '#1d4eaf',
    primaryColorSuppl: '#3c82f6',
    bodyColor: '#f6f9ff',
    cardColor: '#ffffff',
    modalColor: '#ffffff',
    popoverColor: '#ffffff',
    textColor1: '#172a46',
    textColor2: '#334967',
    textColor3: '#60718b',
    placeholderColor: '#60718b',
    dividerColor: '#e0e8f4',
  },
  Button: { fontWeight: '600', textColorTextPrimary: '#2563d6' },
  Card: { borderRadius: '20px', titleFontWeight: '700' },
  Input: { borderRadius: '10px' },
};

export const darkThemeOverrides: GlobalThemeOverrides = {
  common: {
    ...shared,
    primaryColor: '#79afff',
    primaryColorHover: '#98c3ff',
    primaryColorPressed: '#639df9',
    primaryColorSuppl: '#89baff',
    bodyColor: '#101827',
    cardColor: '#19253a',
    modalColor: '#19253a',
    popoverColor: '#202e45',
    textColor1: '#eaf2ff',
    textColor2: '#c7d7ef',
    textColor3: '#99aac4',
    placeholderColor: '#99aac4',
    dividerColor: '#2c3c56',
  },
  Button: {
    fontWeight: '600',
    textColorPrimary: '#081932',
    textColorHoverPrimary: '#081932',
    textColorPressedPrimary: '#081932',
    textColorFocusPrimary: '#081932',
    textColorTextPrimary: '#a3caff',
    textColorTextHoverPrimary: '#c9dfff',
    textColorTextPressedPrimary: '#98c3ff',
    textColorTextFocusPrimary: '#a3caff',
  },
  Checkbox: {
    checkMarkColor: '#081932',
    checkMarkColorDisabled: '#7488a6',
    checkMarkColorDisabledChecked: '#7488a6',
  },
  Card: { borderRadius: '20px', titleFontWeight: '700' },
  Input: { borderRadius: '10px' },
};
