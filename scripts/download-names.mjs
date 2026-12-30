import assert from 'node:assert/strict';

// Project IDs and timestamps vary by run. Verify their shape and keep
// the browser's actual suggestion in each evidence report.
export const backupName = /^private-[a-f0-9]{8}-\d{4}-\d\d-\d\dT\d\d-\d\d-\d\d-\d{3}Z\.cadproject\.json$/;
export const plateName = /^[\w-]+-(?:standalone|[a-f0-9]{8}-[a-f0-9]{8}-r[1-9]\d*)-[1-9]\d*pcs-[a-f0-9]{8}-plate-[1-9]\d*(?:-fit-override)?\.3mf$/;
export const platesName = /^[\w-]+-(?:standalone|[a-f0-9]{8}-[a-f0-9]{8}-r[1-9]\d*)-[1-9]\d*pcs-[a-f0-9]{8}-plates(?:-fit-override)?\.zip$/;
export function directName(model,build,format,part='') {
  const suffix=format==='manifest' ? '-manifest.json' : `.${format}`;
  return new RegExp(`^${model}-(?:standalone-build-${build}|[a-f0-9]{8}-[a-f0-9]{8}-r[1-9]\\d*)${part}${suffix.replace('.','\\.')}$`);
}
export function checkName(file, expected) {
  const actual=file.suggestedFilename();
  if(expected instanceof RegExp) assert.match(actual,expected);
  else assert.equal(actual,expected);
  return actual;
}
