import assert from 'node:assert/strict';

// Project IDs and timestamps vary by run. Verify their shape and keep
// the browser's actual suggestion in each evidence report.
export const backupName = /^private-[a-f0-9]{8}-\d{4}-\d\d-\d\dT\d\d-\d\d-\d\d-\d{3}Z\.cadproject\.json$/;
export const plateName = /^[\w-]+-[a-f0-9]{16}-(?:standalone|(?:unverified-)?[a-f0-9]{8}-[a-f0-9]{8}-r[1-9]\d*)-[1-9]\d*pcs-[a-f0-9]{8}-plate-[1-9]\d*(?:-fit-(?:override|unchecked))?\.3mf$/;
export const platesName = /^[\w-]+-[a-f0-9]{16}-(?:standalone|(?:unverified-)?[a-f0-9]{8}-[a-f0-9]{8}-r[1-9]\d*)-[1-9]\d*pcs-[a-f0-9]{8}-plates(?:-fit-(?:override|unchecked))?\.zip$/;
export function directName(model,build,format,part='') {
  const suffix=format==='manifest' ? '-manifest.json' : `.${format}`;
  const dimension=model==='washer'?'bore\\d+(?:p\\d+)?mm-':'';
  return new RegExp(`^${model}-${dimension}[a-f0-9]{16}-(?:standalone-build-${build}|(?:unverified-)?[a-f0-9]{8}-[a-f0-9]{8}-r[1-9]\\d*)${part}${suffix.replace('.','\\.')}$`);
}
export function checkName(file, expected) {
  const actual=file.suggestedFilename();
  if(expected instanceof RegExp) assert.match(actual,expected);
  else assert.equal(actual,expected);
  return actual;
}
