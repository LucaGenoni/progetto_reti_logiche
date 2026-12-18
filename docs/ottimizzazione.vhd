-------------------------------------------------------------------------------
-- Bounding-box area, 2026 version.
--
-- Same entity, ports and memory protocol as project_reti_logiche.vhd (2018),
-- so the 2018 testbenches run unchanged. Two ideas make it faster:
--
-- 1. Pipelined reads. A new address leaves on every clock edge; the byte comes
--    back two edges later together with a tag (row, column, address) that
--    says which pixel it is. One pixel per cycle instead of six to ten.
--
-- 2. The four sides close in. Instead of reading every pixel:
--      SCAN_TOP     forward from the first pixel to the first hit: top row;
--      SCAN_BOTTOM  backward from the last pixel to the first hit: bottom row;
--      SCAN_LEFT    columns from the left, only between top and bottom;
--      SCAN_RIGHT   columns from the right, the same way.
--    The pixels inside the rectangle are mostly never read. When a scan hits,
--    the reads still in flight are dropped and the next side starts.
--
-- With threshold 0 every pixel counts, so the area is rows x columns and no
-- pixel is read. One multiplier serves both products the design needs.
-------------------------------------------------------------------------------

library ieee;
use ieee.std_logic_1164.all;
use ieee.numeric_std.all;

entity project_reti_logiche is
  port (
    i_clk     : in  std_logic;
    i_start   : in  std_logic;
    i_rst     : in  std_logic;
    i_data    : in  std_logic_vector(7 downto 0);
    o_address : out std_logic_vector(15 downto 0);
    o_done    : out std_logic;
    o_en      : out std_logic;
    o_we      : out std_logic;
    o_data    : out std_logic_vector(7 downto 0)
  );
end project_reti_logiche;

architecture ottimizzazione of project_reti_logiche is
  type state_type is (IDLE, HEADER, SIZE, SCAN_TOP, SCAN_BOTTOM, LEFT_INIT, SCAN_LEFT,
                      RIGHT_INIT, SCAN_RIGHT, AREA_INIT, MULTIPLY,
                      WRITE_HIGH, WRITE_LOW, DONE_HIGH, DONE_LOW);
  signal state : state_type;

  -- Header.
  signal columns, rows, threshold : unsigned(7 downto 0);
  signal last_address : unsigned(15 downto 0);

  -- The pixel whose address leaves on the next edge.
  signal row, col : unsigned(7 downto 0);
  signal address  : unsigned(15 downto 0);
  signal col_base : unsigned(15 downto 0);  -- address of (top, col) in column scans
  signal issuing  : boolean;

  -- Reads in flight: tag1 left one edge ago, tag2 two edges ago. The byte for
  -- tag2 is on i_data now.
  signal tag1_valid, tag2_valid : boolean;
  signal tag1_row, tag1_col, tag2_row, tag2_col : unsigned(7 downto 0);
  signal tag1_address, tag2_address : unsigned(15 downto 0);

  -- The sides found so far.
  signal top, bottom, left_col, right_col : unsigned(7 downto 0);
  signal top_col, bottom_col : unsigned(7 downto 0);
  signal top_base, top_address : unsigned(15 downto 0);

  -- The one multiplier.
  signal mul_a, mul_b : unsigned(7 downto 0);
  signal product : unsigned(15 downto 0);
  signal area : unsigned(15 downto 0);
begin
  product <= mul_a * mul_b;

  process (i_clk, i_rst)
    variable hit : boolean;
    variable low, high : unsigned(7 downto 0);

    -- Sends the current address and remembers its tag.
    procedure send is
    begin
      o_en <= '1';
      o_we <= '0';
      o_address <= std_logic_vector(address);
      tag1_valid <= true;
      tag1_row <= row;
      tag1_col <= col;
      tag1_address <= address;
    end procedure;

    -- Nothing sent on this edge.
    procedure idle_bus is
    begin
      o_en <= '0';
      tag1_valid <= false;
    end procedure;

    -- Drops the reads in flight: used when a scan hits.
    procedure flush is
    begin
      o_en <= '0';
      tag1_valid <= false;
      tag2_valid <= false;
    end procedure;
  begin
    if i_rst = '1' then
      state <= IDLE;
      o_en <= '0';
      o_we <= '0';
      o_done <= '0';
      o_address <= (others => '0');
      o_data <= (others => '0');
      tag1_valid <= false;
      tag2_valid <= false;
      issuing <= false;
    elsif rising_edge(i_clk) then
      hit := tag2_valid and unsigned(i_data) >= threshold;
      tag2_valid <= tag1_valid;
      tag2_row <= tag1_row;
      tag2_col <= tag1_col;
      tag2_address <= tag1_address;

      case state is
        when IDLE =>
          idle_bus;
          if i_start = '1' then
            -- Header: columns, rows and threshold at addresses 2, 3, 4.
            -- Here row counts the header bytes sent and col tags them.
            address <= to_unsigned(2, 16);
            row <= (others => '0');
            col <= (others => '0');
            issuing <= true;
            state <= HEADER;
          end if;

        when HEADER =>
          if issuing then
            send;
            address <= address + 1;
            col <= col + 1;
            issuing <= col /= 2;
          else
            idle_bus;
          end if;
          if tag2_valid then
            case to_integer(tag2_col) is
              when 0 => columns <= unsigned(i_data);
              when 1 => rows <= unsigned(i_data);
              when others =>
                threshold <= unsigned(i_data);
                mul_a <= rows;
                mul_b <= columns;
                if columns = 0 or rows = 0 then
                  area <= (others => '0');
                  state <= WRITE_HIGH;
                elsif unsigned(i_data) = 0 then
                  state <= MULTIPLY;   -- every pixel counts: rows x columns
                else
                  state <= SIZE;
                end if;
            end case;
          end if;

        when SIZE =>
          idle_bus;
          last_address <= product + 4;
          row <= (others => '0');
          col <= (others => '0');
          address <= to_unsigned(5, 16);
          issuing <= true;
          state <= SCAN_TOP;

        when SCAN_TOP =>
          if hit then
            flush;
            top <= tag2_row;
            top_col <= tag2_col;
            top_address <= tag2_address;
            top_base <= tag2_address - tag2_col;
            row <= rows - 1;
            col <= columns - 1;
            address <= last_address;
            issuing <= true;
            state <= SCAN_BOTTOM;
          elsif issuing then
            send;
            address <= address + 1;
            if col = columns - 1 then
              col <= (others => '0');
              row <= row + 1;
            else
              col <= col + 1;
            end if;
            issuing <= address /= last_address;
          else
            idle_bus;
            if not tag1_valid then  -- the last read was checked on this edge
              area <= (others => '0');   -- no pixel reaches the threshold
              state <= WRITE_HIGH;
            end if;
          end if;

        when SCAN_BOTTOM =>
          -- Scanning backward always meets the top hit, at the latest.
          if hit then
            flush;
            bottom <= tag2_row;
            bottom_col <= tag2_col;
            state <= LEFT_INIT;
          elsif issuing then
            send;
            address <= address - 1;
            if col = 0 then
              col <= columns - 1;
              row <= row - 1;
            else
              col <= col - 1;
            end if;
            issuing <= address /= top_address;
          else
            idle_bus;
          end if;

        when LEFT_INIT =>
          idle_bus;
          if top_col < bottom_col then low := top_col; else low := bottom_col; end if;
          if low = 0 then
            left_col <= (others => '0');
            state <= RIGHT_INIT;
          else
            left_col <= low;   -- the answer if no column further left has a hit
            row <= top;
            col <= (others => '0');
            address <= top_base;
            col_base <= top_base;
            issuing <= true;
            state <= SCAN_LEFT;
          end if;

        when SCAN_LEFT =>
          if hit then
            flush;
            left_col <= tag2_col;
            state <= RIGHT_INIT;
          elsif issuing then
            send;
            if row = bottom then
              issuing <= col /= left_col - 1;
              row <= top;
              col <= col + 1;
              col_base <= col_base + 1;
              address <= col_base + 1;
            else
              row <= row + 1;
              address <= address + columns;
            end if;
          else
            idle_bus;
            if not tag1_valid then  -- the last read was checked on this edge
              state <= RIGHT_INIT;
            end if;
          end if;

        when RIGHT_INIT =>
          idle_bus;
          if top_col > bottom_col then high := top_col; else high := bottom_col; end if;
          if high = columns - 1 then
            right_col <= high;
            state <= AREA_INIT;
          else
            right_col <= high;
            row <= top;
            col <= columns - 1;
            address <= top_base + columns - 1;
            col_base <= top_base + columns - 1;
            issuing <= true;
            state <= SCAN_RIGHT;
          end if;

        when SCAN_RIGHT =>
          if hit then
            flush;
            right_col <= tag2_col;
            state <= AREA_INIT;
          elsif issuing then
            send;
            if row = bottom then
              issuing <= col /= right_col + 1;
              row <= top;
              col <= col - 1;
              col_base <= col_base - 1;
              address <= col_base - 1;
            else
              row <= row + 1;
              address <= address + columns;
            end if;
          else
            idle_bus;
            if not tag1_valid then  -- the last read was checked on this edge
              state <= AREA_INIT;
            end if;
          end if;

        when AREA_INIT =>
          idle_bus;
          mul_a <= bottom - top + 1;
          mul_b <= right_col - left_col + 1;
          state <= MULTIPLY;

        when MULTIPLY =>
          idle_bus;
          area <= product;
          state <= WRITE_HIGH;

        when WRITE_HIGH =>
          tag1_valid <= false;
          o_en <= '1';
          o_we <= '1';
          o_address <= std_logic_vector(to_unsigned(1, 16));
          o_data <= std_logic_vector(area(15 downto 8));
          state <= WRITE_LOW;

        when WRITE_LOW =>
          tag1_valid <= false;
          o_address <= std_logic_vector(to_unsigned(0, 16));
          o_data <= std_logic_vector(area(7 downto 0));
          state <= DONE_HIGH;

        when DONE_HIGH =>
          tag1_valid <= false;
          o_en <= '0';
          o_we <= '0';
          o_done <= '1';
          state <= DONE_LOW;

        when DONE_LOW =>
          tag1_valid <= false;
          o_done <= '0';
          state <= IDLE;
      end case;
    end if;
  end process;
end ottimizzazione;
