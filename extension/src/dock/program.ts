/**
 * Where the dock program is (DPR-1): `install/install.sh` puts it beside
 * `snake` and `cabbie`. This is the one place the path is named; the
 * headless suites substitute this line in their scratch build copy and
 * check that they did. There is no other path, variable or setting.
 */
export const PROGRAM_PATH = '/usr/local/bin/efny-dock';
