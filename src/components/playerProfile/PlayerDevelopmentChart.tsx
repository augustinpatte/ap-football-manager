import {
  CartesianGrid,
  Line,
  LineChart,
  ResponsiveContainer,
  Tooltip,
  XAxis,
  YAxis,
} from "recharts";
import { ChartContainer } from "../ui/charts/ChartContainer";
import { useChartTheme } from "../ui/charts/chartTheme";
import { type ChartRow, type SeriesKey, yDomain } from "./PlayerProfileDevelopment.helpers";

/** Dash patterns tell the lines apart without colour: the legend draws the same pattern. */
export const SERIES_DASHES = ["", "6 3", "2 3", "10 3 2 3"] as const;

interface PlayerDevelopmentChartProps {
  rows: ChartRow[];
  keys: SeriesKey[];
  labelOf: (key: SeriesKey) => string;
  formatMonth: (time: number) => string;
  /** The text alternative the chart is described by; the readings table is the full one. */
  description: string;
}

export function PlayerDevelopmentChart({
  rows,
  keys,
  labelOf,
  formatMonth,
  description,
}: PlayerDevelopmentChartProps) {
  const theme = useChartTheme();
  const colours = [theme.primary, theme.secondary, theme.textColor, theme.axisColor];
  return (
    <ChartContainer height={200}>
      <div role="img" aria-label={description} className="h-full w-full">
        <ResponsiveContainer width="100%" height="100%">
          <LineChart data={rows} margin={{ top: 8, right: 12, bottom: 0, left: -8 }}>
            <CartesianGrid strokeDasharray="3 3" stroke={theme.gridColor} vertical={false} />
            <XAxis
              dataKey="time"
              type="number"
              scale="time"
              domain={["dataMin", "dataMax"]}
              tickFormatter={formatMonth}
              tick={{ fill: theme.axisColor, fontSize: 12 }}
              axisLine={{ stroke: theme.gridColor }}
              tickLine={false}
              minTickGap={32}
            />
            <YAxis
              domain={yDomain(rows, keys)}
              allowDecimals={false}
              tick={{ fill: theme.axisColor, fontSize: 12 }}
              axisLine={false}
              tickLine={false}
              width={36}
            />
            <Tooltip
              contentStyle={{
                backgroundColor: theme.tooltipBg,
                border: `1px solid ${theme.tooltipBorder}`,
                borderRadius: 8,
                fontSize: 12,
                color: theme.tooltipText,
              }}
              labelFormatter={(time) => formatMonth(Number(time))}
              formatter={(value, name) => [String(value), labelOf(name as SeriesKey)]}
            />
            {keys.map((key, index) => (
              <Line
                key={key}
                type="linear"
                dataKey={key}
                name={key}
                stroke={colours[index % colours.length]}
                strokeWidth={2}
                strokeDasharray={SERIES_DASHES[index % SERIES_DASHES.length]}
                dot={{ r: 3 }}
                connectNulls={false}
                isAnimationActive={false}
              />
            ))}
          </LineChart>
        </ResponsiveContainer>
      </div>
    </ChartContainer>
  );
}
