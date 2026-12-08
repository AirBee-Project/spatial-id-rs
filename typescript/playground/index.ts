/// <reference types="node" />

import { SpatialIdMap } from "@airbee-project/spatial-id/collection/http";
import { Query } from "@airbee-project/spatial-id/query";
import { RangeId } from "@airbee-project/spatial-id/spatial-id";

const map = await SpatialIdMap.open(
  "https://s3.airbee.jp/public/bldg_risk.sid",
  "uint32",
);

const result = await Query.from(map).get(RangeId.create(0, 0, 0, 0));
for (const [flexId, value] of result.flexIds()) {
  console.log(String(flexId), value);
}
