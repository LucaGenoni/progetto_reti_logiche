-- Trace testbench, added in 2026 for the web simulator.
--
-- Loads a memory image from a text file (whitespace-separated bytes, the first
-- one at address 2: columns, rows, threshold, then the pixels), runs the
-- component once and writes one line per rising clock edge with the values the
-- component drives at that edge:
--
--   cycle o_en o_we o_address o_data o_done i_data
--
-- Bits are written as '0', '1' or 'U'; vectors in decimal, or '-' while undefined.
-- The first line is the edge that samples i_start = '1'; the last one is the
-- edge after o_done goes back to '0'.

library ieee;
use ieee.std_logic_1164.all;
use ieee.numeric_std.all;
use std.textio.all;

entity trace_tb is
  generic (
    image_file : string := "image.txt";
    trace_file : string := "trace.txt"
  );
end trace_tb;

architecture sim of trace_tb is
  constant period : time := 10 ns;

  signal clk, rst, start, done, en, we : std_logic := '0';
  signal address : std_logic_vector(15 downto 0);
  signal mem_out, mem_in : std_logic_vector(7 downto 0);

  type ram_type is array (0 to 65535) of std_logic_vector(7 downto 0);

  impure function load_image return ram_type is
    file f : text open read_mode is image_file;
    variable l : line;
    variable value : integer;
    variable good : boolean;
    variable ram : ram_type := (others => (others => '0'));
    variable addr : natural := 2;
  begin
    while not endfile(f) loop
      readline(f, l);
      loop
        read(l, value, good);
        exit when not good;
        ram(addr) := std_logic_vector(to_unsigned(value, 8));
        addr := addr + 1;
      end loop;
    end loop;
    return ram;
  end function;

  signal ram : ram_type := load_image;
  signal running : boolean := true;

  function vec(v : std_logic_vector) return string is
  begin
    if is_x(v) then
      return "-";
    end if;
    return integer'image(to_integer(unsigned(v)));
  end function;

  function bit_char(b : std_logic) return character is
  begin
    case b is
      when '0' => return '0';
      when '1' => return '1';
      when others => return 'U';
    end case;
  end function;
begin
  uut : entity work.project_reti_logiche
    port map (
      i_clk => clk, i_start => start, i_rst => rst, i_data => mem_out,
      o_address => address, o_done => done, o_en => en, o_we => we, o_data => mem_in
    );

  clock : process
  begin
    while running loop
      clk <= '0';
      wait for period / 2;
      clk <= '1';
      wait for period / 2;
    end loop;
    wait;
  end process;

  memory : process (clk)
  begin
    if rising_edge(clk) and en = '1' then
      if we = '1' then
        ram(to_integer(unsigned(address))) <= mem_in;
        mem_out <= mem_in;
      else
        mem_out <= ram(to_integer(unsigned(address)));
      end if;
    end if;
  end process;

  stimulus : process
    file f : text open write_mode is trace_file;
    variable l : line;
    variable cycle : natural := 0;
    variable finished : boolean := false;
  begin
    rst <= '1';
    wait until rising_edge(clk);
    rst <= '0';
    wait until rising_edge(clk);
    start <= '1';
    loop
      wait until rising_edge(clk);
      write(l, integer'image(cycle) & ' ' & bit_char(en) & ' ' & bit_char(we) & ' '
        & vec(address) & ' ' & vec(mem_in) & ' ' & bit_char(done) & ' ' & vec(mem_out));
      writeline(f, l);
      start <= '0';
      cycle := cycle + 1;
      exit when finished;
      finished := done = '1';
    end loop;
    report "area " & integer'image(to_integer(unsigned(ram(1)) & unsigned(ram(0))));
    running <= false;
    wait;
  end process;
end sim;
